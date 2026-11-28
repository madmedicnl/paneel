//! Open work read from a queue file: the items under one heading, and the
//! items the operator is waiting on somebody else for.

use crate::config::TodoSource;
use crate::util;

pub struct Task {
    pub text: String,
}

pub fn read(sources: &[TodoSource]) -> (Vec<Task>, Vec<Task>) {
    let mut open = Vec::new();
    let mut waiting = Vec::new();
    for source in sources {
        let Ok(text) = std::fs::read_to_string(&source.path) else {
            continue;
        };
        let mut section = String::new();
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("## ") {
                section = rest.trim().to_string();
                continue;
            }
            let is_waiting = section.eq_ignore_ascii_case("waiting on other people");
            let is_open = section.starts_with(&source.heading);
            if !is_waiting && !is_open {
                continue;
            }
            let line = line.trim();
            let Some(rest) = line.strip_prefix("- ") else {
                continue;
            };
            let text = util::strip_markdown(rest);
            if text.to_ascii_lowercase().contains("merged") {
                continue;
            }
            let task = Task {
                text: util::shorten(&text, 300),
            };
            if is_waiting {
                waiting.push(task);
            } else {
                open.push(task);
            }
        }
    }
    (open, waiting)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn open_and_waiting_are_split_by_heading() {
        let dir = std::env::temp_dir().join("paneel-queue-test");
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("TODO.md");
        std::fs::write(
            &file,
            "# queue\n\n## Now\n\n- one (added by A)\n- two — merged, done\n\n\
             ## Waiting on other people\n\n- three\n",
        )
        .unwrap();
        let source = TodoSource {
            path: file,
            heading: "Now".into(),
            name: "test".into(),
        };
        let (open, waiting) = read(&[source]);
        assert_eq!(open.len(), 1);
        assert_eq!(open[0].text, "one (added by A)");
        assert_eq!(waiting.len(), 1);
        assert_eq!(waiting[0].text, "three");
        let _ = std::fs::remove_dir_all(&dir);
        let _ = PathBuf::new();
    }
}
