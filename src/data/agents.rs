//! The agents that are running right now: which one, in which folder, and for
//! how long. Found in `/proc`, so it works for any terminal and any session.

use std::path::Path;

pub struct Agent {
    pub name: String,
    pub dir: String,
    pub elapsed: String,
    pub secs: u64,
}

/// The command names that count as an agent. Exact matches only: a folder
/// called `opencode-cache` must not look like a running agent.
const KNOWN: &[&str] = &[
    "opencode",
    "claude",
    "claude-code",
    "codex",
    "gemini",
    "cursor-agent",
    "aider",
    "goose",
    "openclaw",
    "hermes",
    "continue",
];

pub fn read() -> Vec<Agent> {
    let uptime = read_uptime();
    let mut agents = Vec::new();
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return agents;
    };
    for entry in entries.flatten() {
        let Some(pid) = entry
            .file_name()
            .to_str()
            .and_then(|name| name.parse::<u32>().ok())
        else {
            continue;
        };
        let Ok(raw) = std::fs::read(format!("/proc/{pid}/cmdline")) else {
            continue;
        };
        let argv: Vec<String> = raw
            .split(|byte| *byte == 0)
            .filter(|part| !part.is_empty())
            .map(|part| String::from_utf8_lossy(part).to_string())
            .collect();
        let Some(name) = agent_name(&argv) else {
            continue;
        };
        let Ok(cwd) = std::fs::read_link(format!("/proc/{pid}/cwd")) else {
            continue;
        };
        let Some((start, tty)) = read_stat(pid) else {
            continue;
        };
        // A service without a terminal is infrastructure, not a session the
        // operator is sitting in.
        if tty == 0 {
            continue;
        }
        let secs = uptime
            .map(|uptime| uptime.saturating_sub(start))
            .unwrap_or(0);
        agents.push(Agent {
            name,
            dir: shorten_home(&cwd),
            elapsed: human_elapsed(secs),
            secs,
        });
    }
    // A TUI and its server are two processes of one session: keep one per
    // agent and folder, the oldest.
    agents.sort_by_key(|agent| std::cmp::Reverse(agent.secs));
    agents.dedup_by(|a, b| a.name == b.name && a.dir == b.dir);
    agents
}

/// The agent an argv starts, if it starts one. Only the program itself (or
/// the script an interpreter was given) counts: a shell or a terminal that
/// merely has `opencode` in its arguments is not an agent.
pub fn agent_name(argv: &[String]) -> Option<String> {
    const INTERPRETERS: &[&str] = &[
        "node", "bun", "deno", "python", "python3", "ruby", "perl", "npx",
    ];
    let first = argv.first()?;
    let name = base_name(first);
    if KNOWN.contains(&name) {
        return Some(name.to_string());
    }
    if INTERPRETERS.contains(&name) {
        for part in argv.iter().skip(1) {
            let candidate = base_name(part);
            if KNOWN.contains(&candidate) {
                return Some(candidate.to_string());
            }
        }
    }
    None
}

fn base_name(part: &str) -> &str {
    let name = Path::new(part)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(part);
    name.strip_suffix(".exe").unwrap_or(name)
}

fn shorten_home(path: &Path) -> String {
    if let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) {
        if let Ok(rest) = path.strip_prefix(&home) {
            if rest.as_os_str().is_empty() {
                return "~".to_string();
            }
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

fn read_uptime() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/uptime").ok()?;
    text.split_whitespace()
        .next()?
        .parse::<f64>()
        .ok()
        .map(|secs| secs as u64)
}

fn read_stat(pid: u32) -> Option<(u64, i64)> {
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    let after = stat.rsplit_once(')')?.1;
    let fields: Vec<&str> = after.split_whitespace().collect();
    // After the command: state is 3, tty_nr is 7, starttime is 22; here they
    // are index 4 and 19.
    let tty = fields.get(4)?.parse::<i64>().ok()?;
    let ticks = fields.get(19)?.parse::<u64>().ok()?;
    Some((ticks / 100, tty)) // CLK_TCK is 100 on Linux
}

pub fn human_elapsed(secs: u64) -> String {
    if secs < 90 {
        format!("{secs} s")
    } else if secs < 3600 {
        format!("{} min", secs / 60)
    } else if secs < 86_400 {
        format!("{}u {:02}m", secs / 3600, (secs % 3600) / 60)
    } else {
        format!("{}d {}u", secs / 86_400, (secs % 86_400) / 3600)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_agent_is_found_through_node() {
        let argv = vec![
            "node".to_string(),
            "/usr/lib/node_modules/opencode/bin/opencode".to_string(),
        ];
        assert_eq!(agent_name(&argv).as_deref(), Some("opencode"));
    }

    #[test]
    fn a_similar_folder_is_not_an_agent() {
        let argv = vec![
            "bash".to_string(),
            "-lc".to_string(),
            "ls /home/druid/opencode-cache".to_string(),
        ];
        assert!(agent_name(&argv).is_none());
    }

    #[test]
    fn a_shell_or_terminal_that_mentions_an_agent_is_not_one() {
        let fish = vec![
            "fish".to_string(),
            "-c".to_string(),
            "opencode --continue".to_string(),
        ];
        assert!(agent_name(&fish).is_none());
        let kitty = vec![
            "kitty".to_string(),
            "--class".to_string(),
            "opencode".to_string(),
        ];
        assert!(agent_name(&kitty).is_none());
    }

    #[test]
    fn elapsed_time_reads_like_a_clock() {
        assert_eq!(human_elapsed(42), "42 s");
        assert_eq!(human_elapsed(600), "10 min");
        assert_eq!(human_elapsed(3600 + 14 * 60), "1u 14m");
        assert_eq!(human_elapsed(86_400 * 2 + 3600 * 4), "2d 4u");
    }
}
