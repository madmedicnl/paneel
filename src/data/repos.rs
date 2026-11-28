//! A repository at a glance: branch, dirt, and how far it is from its upstream.

use std::path::Path;
use std::process::Command;

pub struct Repo {
    pub name: String,
    pub branch: String,
    pub dirty: usize,
    pub ahead: i64,
    pub behind: i64,
    pub last: String,
}

pub fn look(path: &Path) -> Repo {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let git = |args: &[&str]| -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|| "?".into());
    let dirty = git(&["status", "--porcelain"])
        .map(|text| text.lines().count())
        .unwrap_or(0);
    let ahead = git(&["rev-list", "--count", "@{u}..HEAD"])
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let behind = git(&["rev-list", "--count", "HEAD..@{u}"])
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let last = git(&["log", "-1", "--date=short", "--format=%cd · %s"])
        .unwrap_or_else(|| "geen commits".into());
    Repo {
        name,
        branch,
        dirty,
        ahead,
        behind,
        last,
    }
}
