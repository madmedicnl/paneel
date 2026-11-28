//! The machine: load, memory, uptime and the mounted filesystems.

use std::collections::HashMap;
use std::process::Command;

#[derive(Default)]
pub struct System {
    pub load: String,
    pub memory: String,
    pub uptime: String,
}

#[derive(Clone)]
pub struct Disk {
    pub mount: String,
    pub used: String,
    pub size: String,
    pub percent: u8,
}

pub fn read() -> System {
    let load = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .map(|text| {
            text.split_whitespace()
                .take(3)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_else(|| "—".into());

    let memory = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            let mut total = None;
            let mut free = None;
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    total = rest
                        .split_whitespace()
                        .next()
                        .and_then(|n| n.parse::<u64>().ok());
                }
                if let Some(rest) = line.strip_prefix("MemAvailable:") {
                    free = rest
                        .split_whitespace()
                        .next()
                        .and_then(|n| n.parse::<u64>().ok());
                }
            }
            let total = total?;
            let free = free?;
            Some(format!(
                "{:.1} / {:.1} GB",
                (total - free) as f64 / 1_048_576.0,
                total as f64 / 1_048_576.0
            ))
        })
        .unwrap_or_else(|| "—".into());

    let uptime = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|text| text.split_whitespace().next()?.parse::<f64>().ok())
        .map(|secs| {
            let days = (secs / 86_400.0) as u64;
            let hours = ((secs % 86_400.0) / 3_600.0) as u64;
            if days > 0 {
                format!("{days}d {hours}u")
            } else {
                format!("{hours}u")
            }
        })
        .unwrap_or_else(|| "—".into());

    System {
        load,
        memory,
        uptime,
    }
}

/// Every mounted real filesystem, one row per device. Btrfs subvolumes that
/// share a device are folded into the shortest mount (`/`), so `/home` and
/// `/var/log` do not repeat the root disk.
pub fn disks() -> Vec<Disk> {
    let out = Command::new("df")
        .args(["-h", "--output=source,target,fstype,used,size,pcent"])
        .output();
    let Ok(out) = out else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut by_source: HashMap<String, Disk> = HashMap::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 6 {
            continue;
        }
        let (source, mount, fstype, used, size, percent) = (
            fields[0], fields[1], fields[2], fields[3], fields[4], fields[5],
        );
        // Only real block devices; pseudo filesystems and snap loops have no
        // place on a dashboard.
        if !source.starts_with("/dev/") || fstype == "squashfs" {
            continue;
        }
        let percent = percent.trim_end_matches('%').parse::<u8>().unwrap_or(0);
        let disk = Disk {
            mount: mount.to_string(),
            used: used.to_string(),
            size: size.to_string(),
            percent,
        };
        by_source
            .entry(source.to_string())
            .and_modify(|current| {
                if mount.len() < current.mount.len() {
                    *current = disk.clone();
                }
            })
            .or_insert(disk);
    }
    let mut disks: Vec<Disk> = by_source.into_values().collect();
    disks.sort_by(|a, b| {
        rank(&a.mount)
            .cmp(&rank(&b.mount))
            .then(a.mount.cmp(&b.mount))
    });
    disks
}

fn rank(mount: &str) -> u8 {
    match mount {
        "/" => 0,
        "/boot" => 1,
        _ => 2,
    }
}
