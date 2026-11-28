//! The post, asked of letterbox in one go.
//!
//! `lb --summary` is one IMAP session for the counts and the newest five
//! messages. A child that wedges is given forty-five seconds and then
//! reported; the last known counts stay on screen, because an old count is
//! truer than a blank one.

use std::path::PathBuf;
use std::process::Command;

use crate::util;

#[derive(Default, Clone, Debug)]
pub struct Mail {
    pub unread: Option<usize>,
    pub fresh: Option<usize>,
    pub recent: Vec<Row>,
    pub problem: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Row {
    /// `14:11`, or a date when the message is not from today.
    pub when: String,
    pub from: String,
    pub subject: String,
}

fn lb_path() -> PathBuf {
    let local = util::home().join(".local/bin/lb");
    if local.is_file() {
        local
    } else {
        PathBuf::from("lb")
    }
}

/// Blocking: call it from a thread, never from the draw loop.
pub fn fetch() -> Mail {
    let lb = lb_path();
    let mut mail = Mail::default();
    let out = Command::new("timeout")
        .args(["45"])
        .arg(&lb)
        .arg("--summary")
        .output()
        .or_else(|_| Command::new(&lb).arg("--summary").output());
    let out = match out {
        Ok(out) => out,
        Err(err) => {
            mail.problem = Some(format!("lb: {err}"));
            return mail;
        }
    };
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        let first = why.lines().next().unwrap_or("").trim().to_string();
        mail.problem = Some(match (out.status.code(), first.is_empty()) {
            (Some(124), _) => "lb deed er langer dan 45 s over".to_string(),
            (_, false) => first,
            (Some(code), true) => format!("lb stopte met code {code}"),
            (None, true) => "lb werd afgebroken".to_string(),
        });
        return mail;
    }
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let line = line.trim_end();
        if let Some(value) = line.strip_prefix("unread ") {
            mail.unread = value.trim().parse().ok();
        } else if let Some(value) = line.strip_prefix("fresh ") {
            mail.fresh = value.trim().parse().ok();
        } else if let Some(rest) = line.strip_prefix("mail ") {
            if let Some(row) = parse_row(rest, &today) {
                mail.recent.push(row);
            }
        }
    }
    if mail.unread.is_none() {
        mail.problem = Some("lb gaf geen telling".to_string());
    }
    mail
}

/// `2026-11-28 14:11 info@example.com  Subject`
fn parse_row(rest: &str, today: &str) -> Option<Row> {
    let mut parts = rest.splitn(3, ' ');
    let date = parts.next()?.trim();
    let time = parts.next()?.trim();
    let tail = parts.next().unwrap_or("").trim();
    let (from, subject) = tail.split_once(' ').unwrap_or((tail, ""));
    if date.len() != 10 || !date.as_bytes().contains(&b'-') {
        return None;
    }
    let when = if date == today {
        time.to_string()
    } else {
        // `dd/mm`, the part of a date a glance needs.
        let mut fields = date.split('-');
        let _year = fields.next();
        let month = fields.next().unwrap_or("");
        let day = fields.next().unwrap_or("");
        format!("{day}/{month}")
    };
    Some(Row {
        when,
        from: from.trim().to_string(),
        subject: util::strip_markdown(subject.trim()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_row_loses_the_date_when_it_is_today() {
        let row = parse_row(
            "2026-11-28 14:11 info@example.com  Hello there",
            "2026-11-28",
        )
        .expect("row");
        assert_eq!(row.when, "14:11");
        assert_eq!(row.from, "info@example.com");
        assert_eq!(row.subject, "Hello there");
    }

    #[test]
    fn an_older_row_keeps_a_short_date() {
        let row = parse_row("2026-11-02 09:00 a@b.nl  Re: plan", "2026-11-28").expect("row");
        assert_eq!(row.when, "02/11");
    }

    #[test]
    fn nonsense_is_not_a_row() {
        assert!(parse_row("not a date at all", "2026-11-28").is_none());
    }
}
