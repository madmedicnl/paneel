//! Small helpers shared by the panels: paths, widths, markdown as plain text.

use std::path::{Path, PathBuf};

use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

pub fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

/// `~` and a bare name are relative to the home folder, the way paneel's
/// config has always read them; an absolute path is left alone.
pub fn expand(value: &str) -> PathBuf {
    let value = value.trim();
    if let Some(rest) = value.strip_prefix("~/") {
        return home().join(rest);
    }
    if value == "~" {
        return home();
    }
    let path = Path::new(value);
    if path.is_absolute() {
        path.to_path_buf()
    } else {
        home().join(path)
    }
}

/// The operator's documents folder, from the XDG setting when it is there.
pub fn documents_dir() -> PathBuf {
    let home = home();
    if let Ok(text) = std::fs::read_to_string(home.join(".config/user-dirs.dirs")) {
        for line in text.lines() {
            if let Some(value) = line.trim().strip_prefix("XDG_DOCUMENTS_DIR=") {
                let value = value.trim().trim_matches('"');
                let value = value.replace("$HOME", &home.display().to_string());
                let path = PathBuf::from(value);
                if path.is_dir() {
                    return path;
                }
            }
        }
    }
    for name in ["Documenten", "Documents"] {
        let path = home.join(name);
        if path.is_dir() {
            return path;
        }
    }
    home.join("Documents")
}

/// One line, never wider than asked, on character boundaries. Tabs and runs
/// of spaces are flattened: a panel is a summary, not a page.
pub fn shorten(text: &str, width: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if width == 0 {
        return String::new();
    }
    if UnicodeWidthStr::width(flat.as_str()) <= width {
        return flat;
    }
    let mut out = String::new();
    let mut used = 0usize;
    for ch in flat.chars() {
        let w = UnicodeWidthChar::width(ch).unwrap_or(0);
        if used + w + 1 > width {
            break;
        }
        out.push(ch);
        used += w;
    }
    out.push('…');
    out
}

/// Markdown read aloud: emphasis, links and code ticks off, the words kept.
pub fn strip_markdown(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        match chars[i] {
            '!' if i + 1 < chars.len() && chars[i + 1] == '[' => {
                // ![alt](url) — keep the alt text.
                if let Some((alt, next)) = take_bracketed(&chars, i + 2) {
                    out.push_str(&alt);
                    i = skip_destination(&chars, next);
                    continue;
                }
                i += 1;
            }
            '[' => {
                if i + 1 < chars.len() && chars[i + 1] == '[' {
                    // [[note|alias]] — the alias, else the note.
                    if let Some((inner, next)) = take_double_bracketed(&chars, i + 2) {
                        out.push_str(inner.split('|').next_back().unwrap_or(&inner));
                        i = next;
                        continue;
                    }
                }
                if let Some((label, next)) = take_bracketed(&chars, i + 1) {
                    out.push_str(&label);
                    i = skip_destination(&chars, next);
                    continue;
                }
                i += 1;
            }
            '*' | '_' | '`' | '~' => i += 1,
            _ => {
                out.push(chars[i]);
                i += 1;
            }
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn take_bracketed(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut depth = 1usize;
    let mut out = String::new();
    let mut i = start;
    while i < chars.len() {
        match chars[i] {
            '[' => depth += 1,
            ']' => {
                depth -= 1;
                if depth == 0 {
                    return Some((out, i + 1));
                }
            }
            _ => {}
        }
        out.push(chars[i]);
        i += 1;
    }
    None
}

fn take_double_bracketed(chars: &[char], start: usize) -> Option<(String, usize)> {
    let mut out = String::new();
    let mut i = start;
    while i + 1 < chars.len() {
        if chars[i] == ']' && chars[i + 1] == ']' {
            return Some((out, i + 2));
        }
        out.push(chars[i]);
        i += 1;
    }
    None
}

/// After `[text]`, skip `(destination)` when it follows.
fn skip_destination(chars: &[char], mut i: usize) -> usize {
    if i < chars.len() && chars[i] == '(' {
        let mut depth = 1usize;
        i += 1;
        while i < chars.len() {
            match chars[i] {
                '(' => depth += 1,
                ')' => {
                    depth -= 1;
                    if depth == 0 {
                        return i + 1;
                    }
                }
                _ => {}
            }
            i += 1;
        }
    }
    i
}

pub fn human_age(secs: u64) -> String {
    if secs < 90 {
        format!("{secs} s")
    } else if secs < 3600 {
        format!("{} min", secs / 60)
    } else if secs < 86_400 {
        format!("{} u", secs / 3600)
    } else {
        format!("{} d", secs / 86_400)
    }
}
