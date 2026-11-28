//! What the operator asked to look at, read from `~/.config/paneel/config.toml`.
//!
//! The format is deliberately the old one — one `key = value` per line, with
//! `repo` and `todo` repeated — so an existing config keeps working. New keys
//! have defaults and never need to be written.

use std::path::PathBuf;

use crate::util;

pub struct TodoSource {
    pub path: PathBuf,
    pub heading: String,
    pub name: String,
}

#[derive(Clone)]
pub struct Column {
    pub id: String,
    pub title: String,
}

pub struct Config {
    pub notes: PathBuf,
    pub repos: Vec<PathBuf>,
    pub todos: Vec<TodoSource>,
    pub theme: String,
    pub mail: bool,
    pub editor: String,
    pub kanban_note: String,
    pub hide_done: bool,
    pub hide_done_kanban: bool,
    pub columns: Vec<Column>,
}

impl Default for Config {
    fn default() -> Self {
        let home = util::home();
        let mut repos = Vec::new();
        for name in ["sdrcrow", "letterbox", "sdrmagpie", "peepin"] {
            let path = home.join(name);
            if path.is_dir() {
                repos.push(path);
            }
        }
        let mut todos = Vec::new();
        let todo = home.join("sdrcrow/docs/internal/TODO.md");
        if todo.is_file() {
            todos.push(TodoSource {
                path: todo,
                heading: "Now".to_string(),
                name: "SDRCrow".to_string(),
            });
        }
        // The operator asked for nano as the one default; a line
        // `editor = …` in the config is the only thing that changes it.
        let editor = "nano".to_string();
        Self {
            notes: util::documents_dir().join("notities"),
            repos,
            todos,
            theme: "terminal".to_string(),
            mail: true,
            editor,
            kanban_note: "kanban.md".to_string(),
            hide_done: false,
            hide_done_kanban: true,
            columns: default_columns(),
        }
    }
}

fn default_columns() -> Vec<Column> {
    vec![
        Column {
            id: "todo".to_string(),
            title: "Te doen".to_string(),
        },
        Column {
            id: "doing".to_string(),
            title: "Bezig".to_string(),
        },
        Column {
            id: "done".to_string(),
            title: "Klaar".to_string(),
        },
    ]
}

impl Config {
    pub fn load() -> Self {
        Self::load_from(&util::home().join(".config/paneel/config.toml"))
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        let mut cfg = Self::default();
        let Ok(text) = std::fs::read_to_string(path) else {
            return cfg;
        };
        cfg.apply(&text);
        cfg
    }

    /// Read the line format. Unknown keys and malformed lines are skipped:
    /// a typo in one line must not take the screen down.
    pub fn apply(&mut self, text: &str) {
        let mut repos = Vec::new();
        let mut todos = Vec::new();
        let mut columns = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            let value = value.trim().trim_matches('"');
            match key {
                "theme" => self.theme = value.to_string(),
                "notes" => self.notes = util::expand(value),
                "editor" => self.editor = value.to_string(),
                "kanban_note" => self.kanban_note = value.to_string(),
                "mail" => self.mail = truthy(value),
                "hide_done" => self.hide_done = truthy(value),
                "hide_done_kanban" => self.hide_done_kanban = truthy(value),
                "repo" => repos.push(util::expand(value)),
                "todo" => {
                    let (file, rest) = value.split_once("::").unwrap_or((value, ""));
                    let (heading, name) = rest.split_once("::").unwrap_or((rest, ""));
                    todos.push(TodoSource {
                        path: util::expand(file.trim()),
                        heading: if heading.trim().is_empty() {
                            "Now".to_string()
                        } else {
                            heading.trim().to_string()
                        },
                        name: if name.trim().is_empty() {
                            "taken".to_string()
                        } else {
                            name.trim().to_string()
                        },
                    });
                }
                "column" => {
                    let (id, title) = value.split_once(':').unwrap_or((value, value));
                    if !id.trim().is_empty() {
                        columns.push(Column {
                            id: id.trim().to_string(),
                            title: if title.trim().is_empty() {
                                id.trim().to_string()
                            } else {
                                title.trim().to_string()
                            },
                        });
                    }
                }
                _ => {}
            }
        }
        if !repos.is_empty() {
            self.repos = repos;
        }
        if !todos.is_empty() {
            self.todos = todos;
        }
        if !columns.is_empty() {
            self.columns = columns;
        }
        if self.columns.len() < 2 {
            self.columns = default_columns();
        }
    }

    /// Where a card made on the board is written: a name is a file in the
    /// notes folder, a path is a path.
    pub fn kanban_path(&self) -> PathBuf {
        let value = self.kanban_note.trim();
        if value.starts_with('~')
            || value.contains('/')
            || std::path::Path::new(value).is_absolute()
        {
            util::expand(value)
        } else {
            self.notes.join(value)
        }
    }

    pub fn column_title(&self, id: &str) -> String {
        self.columns
            .iter()
            .find(|column| column.id == id)
            .map(|column| column.title.clone())
            .unwrap_or_else(|| id.to_string())
    }
}

/// Remember a theme without touching the rest of the file.
pub fn save_theme(name: &str) -> std::io::Result<()> {
    save_theme_to(&util::home().join(".config/paneel/config.toml"), name)
}

pub fn save_theme_to(path: &std::path::Path, name: &str) -> std::io::Result<()> {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    let mut found = false;
    for line in text.lines() {
        let is_theme = line
            .split_once('=')
            .map(|(key, _)| key.trim() == "theme")
            .unwrap_or(false);
        if is_theme {
            out.push(format!("theme = {name}"));
            found = true;
        } else {
            out.push(line.to_string());
        }
    }
    if !found {
        out.push(format!("theme = {name}"));
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut text = out.join("\n");
    text.push('\n');
    std::fs::write(path, text)
}

fn truthy(value: &str) -> bool {
    matches!(
        value.trim().to_ascii_lowercase().as_str(),
        "1" | "true" | "yes" | "on" | "ja" | "aan"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_format_still_reads() {
        let mut cfg = Config::default();
        cfg.apply(
            "theme = tokyo-night\n\
             notes = ~/notities\n\
             repo = sdrcrow\n\
             todo = sdrcrow/docs/internal/TODO.md :: Now :: SDRCrow\n",
        );
        assert_eq!(cfg.theme, "tokyo-night");
        assert!(cfg.notes.ends_with("notities"));
        assert_eq!(cfg.repos.len(), 1);
        assert_eq!(cfg.todos.len(), 1);
        assert_eq!(cfg.todos[0].heading, "Now");
    }

    #[test]
    fn a_broken_line_is_skipped_and_the_rest_kept() {
        let mut cfg = Config::default();
        cfg.apply("this is not a setting\ntheme = nord\n");
        assert_eq!(cfg.theme, "nord");
    }

    #[test]
    fn nano_is_the_default_editor() {
        assert_eq!(Config::default().editor, "nano");
    }

    #[test]
    fn columns_can_be_configured() {
        let mut cfg = Config::default();
        cfg.apply("column = later:Wacht\ncolumn = now:Nu\n");
        assert_eq!(cfg.columns.len(), 2);
        assert_eq!(cfg.columns[0].id, "later");
        assert_eq!(cfg.column_title("now"), "Nu");
    }

    #[test]
    fn saving_a_theme_keeps_the_other_lines() {
        let dir = std::env::temp_dir().join(format!("paneel-config-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("config.toml");
        std::fs::write(&file, "# mijn paneel\nrepo = sdrcrow\ntheme = nord\n").unwrap();
        save_theme_to(&file, "dracula").unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("repo = sdrcrow"));
        assert!(text.contains("theme = dracula"));
        assert!(!text.contains("theme = nord"));
        assert!(text.starts_with("# mijn paneel"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
