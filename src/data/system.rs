//! The machine: load, memory, uptime and the filesystems that matter.

use std::process::Command;

#[derive(Default)]
pub struct System {
    pub load: String,
    pub memory: String,
    pub uptime: String,
}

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

/// The filesystems the operator cares about, as `df` reports them: a mount,
/// what it holds and how full it is. `/home` on the same filesystem as `/` is
/// the same disk and is said once.
pub fn disks() -> Vec<Disk> {
    let out = Command::new("df")
        .args(["-h", "--output=target,used,size,pcent", "/", "/home"])
        .output();
    let Ok(out) = out else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut disks: Vec<Disk> = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 4 {
            continue;
        }
        let percent = fields[3].trim_end_matches('%').parse::<u8>().unwrap_or(0);
        if disks
            .iter()
            .any(|disk| disk.used == fields[1] && disk.size == fields[2])
        {
            continue;
        }
        disks.push(Disk {
            mount: fields[0].to_string(),
            used: fields[1].to_string(),
            size: fields[2].to_string(),
            percent,
        });
    }
    disks
}
