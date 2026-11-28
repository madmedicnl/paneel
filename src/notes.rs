//! The notes folder: the tree, the tasks inside every note, and the writes
//! that change exactly one line.
//!
//! A note is a plain markdown file. Nothing is kept in a database, nothing is
//! rewritten but the line the operator touched, and a line that no longer
//! looks like the task we last saw is left alone.

use std::collections::HashSet;
use std::io;
use std::path::{Path, PathBuf};

use chrono::{Local, NaiveDate};

use crate::util;

#[derive(Clone, Debug)]
pub struct Entry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
}

#[derive(Clone, Debug)]
pub struct Task {
    pub path: PathBuf,
    pub line: usize,
    pub text: String,
    pub done: bool,
    pub column: Option<String>,
    pub due: Option<NaiveDate>,
}

#[derive(Default)]
pub struct Tree {
    pub entries: Vec<Entry>,
    pub tasks: Vec<Task>,
}

const SKIP_DIRS: &[&str] = &[
    ".git",
    ".obsidian",
    ".trash",
    ".lm-trash",
    ".paneel-trash",
    "node_modules",
    "target",
];

pub fn scan(root: &Path, collapsed: &HashSet<PathBuf>, query: &str) -> Tree {
    let mut tree = Tree::default();
    if !root.is_dir() {
        return tree;
    }
    let query = query.trim().to_ascii_lowercase();
    walk(root, 0, collapsed, &query, &mut tree);
    tree
}

fn walk(
    dir: &Path,
    depth: usize,
    collapsed: &HashSet<PathBuf>,
    query: &str,
    tree: &mut Tree,
) -> bool {
    let Ok(read) = std::fs::read_dir(dir) else {
        return false;
    };
    let mut items: Vec<_> = read.flatten().map(|entry| entry.path()).collect();
    items.sort_by(|a, b| {
        let ad = a.is_dir();
        let bd = b.is_dir();
        bd.cmp(&ad).then_with(|| {
            a.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase()
                .cmp(
                    &b.file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .to_ascii_lowercase(),
                )
        })
    });

    let mut visible = false;
    for path in items {
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .unwrap_or_default();
        if name.starts_with('.') || SKIP_DIRS.contains(&name.as_str()) {
            continue;
        }
        if path.is_dir() {
            let mark = tree.entries.len();
            tree.entries.push(Entry {
                path: path.clone(),
                name,
                depth,
                is_dir: true,
            });
            let has_child = walk(&path, depth + 1, collapsed, query, tree);
            if query.is_empty() || has_child {
                visible = true;
            } else {
                tree.entries.truncate(mark);
            }
            // A collapsed folder keeps its row but hides its children.
            if collapsed.contains(&path) && query.is_empty() {
                tree.entries.truncate(mark + 1);
            }
        } else if is_note(&path) {
            if !query.is_empty() && !name.to_ascii_lowercase().contains(query) {
                continue;
            }
            tree.entries.push(Entry {
                path: path.clone(),
                name,
                depth,
                is_dir: false,
            });
            read_tasks(&path, tree);
            visible = true;
        }
    }
    visible
}

fn is_note(path: &Path) -> bool {
    matches!(
        path.extension().and_then(|ext| ext.to_str()),
        Some("md") | Some("markdown") | Some("mdx")
    )
}

fn read_tasks(path: &Path, tree: &mut Tree) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for (line, raw) in text.lines().enumerate() {
        if let Some(task) = parse_task(path, line, raw) {
            tree.tasks.push(task);
        }
    }
}

fn parse_task(path: &Path, line: usize, raw: &str) -> Option<Task> {
    let trimmed = raw.trim_start();
    let mut chars = trimmed.chars();
    let marker = chars.next()?;
    if !matches!(marker, '-' | '*' | '+') || chars.next() != Some(' ') {
        return None;
    }
    let rest = &trimmed[2..];
    let done = if let Some(after) = rest.strip_prefix("[ ]") {
        let _ = after;
        false
    } else if rest.starts_with("[x]") || rest.starts_with("[X]") {
        true
    } else {
        return None;
    };
    let body = rest.get(3..).unwrap_or("");
    let due = field(body, "due").or_else(|| emoji_date(body, "📅"));
    let column = column_of(body);
    let text = strip_task_meta(body);
    if text.trim().is_empty() {
        return None;
    }
    Some(Task {
        path: path.to_path_buf(),
        line,
        text: util::strip_markdown(&text),
        done,
        column,
        due,
    })
}

fn field(body: &str, name: &str) -> Option<NaiveDate> {
    let start = body.find(&format!("[{name}::"))?;
    let rest = &body[start + name.len() + 3..];
    let end = rest.find(']')?;
    parse_date(rest[..end].trim())
}

fn emoji_date(body: &str, emoji: &str) -> Option<NaiveDate> {
    let at = body.find(emoji)?;
    let rest = body[at + emoji.len()..].trim_start();
    let date = rest.get(..10)?;
    parse_date(date)
}

fn parse_date(value: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(value.trim(), "%Y-%m-%d").ok()
}

fn column_of(body: &str) -> Option<String> {
    let mut found = None;
    let mut at = 0;
    while let Some(pos) = body[at..].find("#kb/") {
        let start = at + pos + 4;
        let rest = &body[start..];
        let end = rest
            .find(|ch: char| ch.is_whitespace() || ch == ']' || ch == ')')
            .unwrap_or(rest.len());
        let id = rest[..end].trim();
        if !id.is_empty() {
            found = Some(id.to_string());
        }
        at = start + end;
        if at >= body.len() {
            break;
        }
    }
    found
}

/// The words of a task without its board tag and date fields: what the
/// preview and the task list show.
pub fn strip_task_meta(body: &str) -> String {
    let column = column_of(body);
    let mut text = clean_text(body);
    if let Some(column) = &column {
        text = text.replace(&format!("#kb/{column}"), "");
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn clean_text(body: &str) -> String {
    let mut text = body.to_string();
    for name in ["due", "start", "completion", "scheduled", "created"] {
        text = remove_field(&text, name);
    }
    for emoji in ["📅", "🛫", "✅", "⏳", "➕"] {
        text = remove_emoji(&text, emoji);
    }
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn remove_field(text: &str, name: &str) -> String {
    let mut out = text.to_string();
    if let Some(start) = out.find(&format!("[{name}::")) {
        if let Some(rel) = out[start..].find(']') {
            out.replace_range(start..start + rel + 1, " ");
        }
    }
    out
}

fn remove_emoji(text: &str, emoji: &str) -> String {
    let mut out = text.to_string();
    if let Some(at) = out.find(emoji) {
        let mut end = at + emoji.len();
        let rest = out[end..].to_string();
        let trimmed = rest.trim_start();
        let skipped = rest.len() - trimmed.len();
        if trimmed.len() >= 10 && parse_date(&trimmed[..10]).is_some() {
            end += skipped + 10;
        }
        out.replace_range(at..end, " ");
    }
    out
}

/// Tick or untick the task on `line`, adding or removing the completion date
/// in the same format the line already uses.
pub fn toggle(path: &Path, line: usize, done: bool) -> io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let mut lines = split_lines(&text);
    let target = lines
        .get(line)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "regel bestaat niet meer"))?;
    let (body, ending) = split_ending(target);
    let today = Local::now().date_naive().format("%Y-%m-%d").to_string();
    lines[line] = format!("{}{ending}", flip_line(body, done, &today));
    write_atomic(path, &lines.concat())
}

fn flip_line(line: &str, done: bool, today: &str) -> String {
    let mut out = line.to_string();
    if done {
        if let Some(at) = out.find("[ ]") {
            out.replace_range(at..at + 3, "[x]");
        }
        if !out.contains("[completion::") && !out.contains('✅') {
            if out.contains("[due::") || out.contains("[start::") {
                out.push_str(&format!(" [completion:: {today}]"));
            } else {
                out.push_str(&format!(" ✅ {today}"));
            }
        }
    } else {
        if let Some(at) = out.find("[x]").or_else(|| out.find("[X]")) {
            out.replace_range(at..at + 3, "[ ]");
        }
        out = remove_field(&out, "completion");
        out = remove_emoji(&out, "✅");
        while out.contains("  ") {
            out = out.replace("  ", " ");
        }
        out = out.trim_end().to_string();
    }
    out
}

/// Put the card in a column: replace the `#kb/…` tag, or add one before the
/// dates at the end of the line.
pub fn set_column(path: &Path, line: usize, column: &str) -> io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let mut lines = split_lines(&text);
    let Some(target) = lines.get(line) else {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "regel bestaat niet meer",
        ));
    };
    let (target, ending) = split_ending(target);
    let mut body = target.to_string();
    if let Some(existing) = column_of(&body) {
        body = body.replace(&format!("#kb/{existing}"), "");
    }
    let at = insertion_point(&body);
    let tag = format!("#kb/{column}");
    if at >= body.len() {
        body = format!("{} {tag}", body.trim_end());
    } else {
        body.insert_str(at, &format!("{tag} "));
    }
    while body.contains("  ") {
        body = body.replace("  ", " ");
    }
    lines[line] = format!("{body}{ending}");
    write_atomic(path, &lines.concat())
}

fn insertion_point(body: &str) -> usize {
    let mut at = body.len();
    for marker in [
        " [due::",
        " [start::",
        " [completion::",
        " 📅",
        " 🛫",
        " ✅",
        " ⏳",
    ] {
        if let Some(pos) = body.find(marker) {
            at = at.min(pos);
        }
    }
    at
}

pub fn read_note(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|err| format!("kon de notitie niet lezen: {err}"))
}

pub fn create_note(root: &Path, title: &str) -> io::Result<PathBuf> {
    let title = title.trim();
    let title = if title.is_empty() {
        "zonder titel"
    } else {
        title
    };
    std::fs::create_dir_all(root)?;
    let mut name = sanitize(title);
    let mut path = root.join(format!("{name}.md"));
    let mut n = 2;
    while path.exists() {
        name = format!("{} {n}", sanitize(title));
        path = root.join(format!("{name}.md"));
        n += 1;
    }
    std::fs::write(&path, format!("# {title}\n\n"))?;
    Ok(path)
}

fn sanitize(title: &str) -> String {
    let mut out = String::new();
    for ch in title.chars() {
        if ch.is_control() || matches!(ch, '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|') {
            out.push('-');
        } else {
            out.push(ch);
        }
    }
    let out = out.trim().trim_matches('.').trim().to_string();
    if out.is_empty() {
        "zonder titel".to_string()
    } else {
        out
    }
}

/// Delete one task line (a kanban card, or a task in the list) and keep the
/// rest of the note exactly as it was, including its line endings.
pub fn delete_task(path: &Path, line: usize) -> io::Result<()> {
    let text = std::fs::read_to_string(path)?;
    let mut lines = split_lines(&text);
    let target = lines
        .get(line)
        .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "regel bestaat niet meer"))?;
    let (body, _) = split_ending(target);
    if parse_task(path, line, body).is_none() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "deze regel is geen taak meer",
        ));
    }
    // A task carries its indented children: deleting the parent must not leave
    // orphan subtasks behind.
    let indent = body.len() - body.trim_start().len();
    let mut end = line + 1;
    while end < lines.len() {
        let (next, _) = split_ending(&lines[end]);
        if next.trim().is_empty() {
            break;
        }
        let next_indent = next.len() - next.trim_start().len();
        if next_indent <= indent {
            break;
        }
        end += 1;
    }
    lines.drain(line..end);
    write_atomic(path, &lines.concat())
}

/// Move a note or folder out of the way instead of deleting it: it lands in
/// `.paneel-trash` in the notes folder, which the tree skips.
pub fn trash(root: &Path, path: &Path) -> io::Result<PathBuf> {
    let trash = root.join(".paneel-trash");
    std::fs::create_dir_all(&trash)?;
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().to_string())
        .unwrap_or_else(|| "zonder naam".to_string());
    let stamp = Local::now().format("%Y%m%d-%H%M%S");
    let mut target = trash.join(format!("{stamp}-{name}"));
    let mut n = 2;
    while target.exists() {
        target = trash.join(format!("{stamp}-{n}-{name}"));
        n += 1;
    }
    std::fs::rename(path, &target)?;
    Ok(target)
}

/// A card made on the board: one task line in the note the board writes to,
/// tagged with the column it was made in.
pub fn create_card(file: &Path, text: &str, column: &str) -> io::Result<()> {
    let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if text.is_empty() {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "een kaart heeft tekst nodig",
        ));
    }
    if let Some(parent) = file.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let mut content = std::fs::read_to_string(file).unwrap_or_default();
    let eol = if content.contains("\r\n") {
        "\r\n"
    } else {
        "\n"
    };
    if content.trim().is_empty() {
        content = format!("# Kanban{eol}{eol}");
    } else if !content.ends_with('\n') {
        content.push_str(eol);
    }
    content.push_str(&format!("- [ ] {text} #kb/{column}{eol}"));
    write_atomic(file, &content)
}

/// Today's note in `journal/YYYY-MM-DD.md`, made from `templates/daily.md`
/// when it is there.
pub fn daily(root: &Path) -> io::Result<PathBuf> {
    let today = Local::now().date_naive();
    let path = root.join("journal").join(format!("{today}.md"));
    if path.exists() {
        return Ok(path);
    }
    std::fs::create_dir_all(path.parent().unwrap_or(root))?;
    let template = std::fs::read_to_string(root.join("templates/daily.md")).ok();
    let text = if let Some(template) = template {
        template
            .replace("{{date}}", &today.to_string())
            .replace("{{time}}", &Local::now().format("%H:%M").to_string())
            .replace("{{title}}", &today.to_string())
    } else {
        format!("# {today}\n\n")
    };
    std::fs::write(&path, text)?;
    Ok(path)
}

/// Split on line breaks, keeping each line's own ending: a note captured with
/// CRLF keeps its CRLF, and only the one line we touch changes.
fn split_lines(text: &str) -> Vec<String> {
    text.split_inclusive('\n').map(str::to_string).collect()
}

fn split_ending(line: &str) -> (&str, &str) {
    if let Some(body) = line.strip_suffix("\r\n") {
        (body, "\r\n")
    } else if let Some(body) = line.strip_suffix('\n') {
        (body, "\n")
    } else {
        (line, "")
    }
}

fn write_atomic(path: &Path, text: &str) -> io::Result<()> {
    let tmp = path.with_file_name(format!(
        ".{}.paneel-tmp",
        path.file_name().unwrap_or_default().to_string_lossy()
    ));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_task_line_is_read_with_its_dates_and_column() {
        let task = parse_task(
            Path::new("notitie.md"),
            3,
            "- [ ] de was doen #kb/doing [due:: 2026-12-01]",
        )
        .expect("task");
        assert_eq!(task.text, "de was doen");
        assert!(!task.done);
        assert_eq!(task.column.as_deref(), Some("doing"));
        assert_eq!(task.due, NaiveDate::from_ymd_opt(2026, 12, 1));
        assert_eq!(task.line, 3);
    }

    #[test]
    fn the_emoji_date_format_is_read_too() {
        let task = parse_task(Path::new("n.md"), 0, "- [x] klaar 📅 2026-11-28").expect("task");
        assert!(task.done);
        assert_eq!(task.text, "klaar");
        assert_eq!(task.due, NaiveDate::from_ymd_opt(2026, 11, 28));
    }

    #[test]
    fn a_plain_list_is_not_a_task() {
        assert!(parse_task(Path::new("n.md"), 0, "- gewoon een punt").is_none());
        assert!(parse_task(Path::new("n.md"), 0, "  - [ ] genest").is_some());
    }

    #[test]
    fn ticking_writes_one_line_and_keeps_the_rest() {
        let dir = std::env::temp_dir().join(format!("paneel-notes-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("n.md");
        std::fs::write(&file, "# titel\n\n- [ ] een\n- [ ] twee\n").unwrap();
        toggle(&file, 3, true).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("- [ ] een"));
        assert!(text.contains("- [x] twee"));
        assert!(text.contains('✅'));
        toggle(&file, 3, false).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("- [ ] twee"));
        assert!(!text.contains('✅'));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_card_is_one_tagged_task_line() {
        let dir = std::env::temp_dir().join(format!("paneel-card-{}", std::process::id()));
        let file = dir.join("kanban.md");
        create_card(&file, "  de was   doen ", "doing").unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("# Kanban"));
        assert!(text.contains("- [ ] de was doen #kb/doing"));
        create_card(&file, "tweede", "todo").unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text.matches("- [ ]").count(), 2);
        assert!(create_card(&file, "   ", "todo").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_a_task_removes_only_that_line() {
        let dir = std::env::temp_dir().join(format!("paneel-del-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("n.md");
        std::fs::write(&file, "# titel\n\n- [ ] een\n- [ ] twee\n").unwrap();
        delete_task(&file, 2).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(!text.contains("- [ ] een"));
        assert!(text.contains("- [ ] twee"));
        assert!(delete_task(&file, 1).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn deleting_a_parent_takes_its_subtasks_with_it() {
        let dir = std::env::temp_dir().join(format!("paneel-del-tree-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("n.md");
        std::fs::write(
            &file,
            "- [ ] ouder\n  - [ ] kind\n    - [ ] kleinkind\n- [ ] zus\n",
        )
        .unwrap();
        delete_task(&file, 0).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert_eq!(text, "- [ ] zus\n");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_deleted_note_goes_to_the_trash() {
        let dir = std::env::temp_dir().join(format!("paneel-trash-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("notitie.md");
        std::fs::write(&file, "# weg\n").unwrap();
        let trashed = trash(&dir, &file).unwrap();
        assert!(!file.exists());
        assert!(trashed.exists());
        assert!(trashed.starts_with(dir.join(".paneel-trash")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_crlf_note_keeps_its_endings() {
        let dir = std::env::temp_dir().join(format!("paneel-crlf-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("n.md");
        std::fs::write(&file, "# titel\r\n\r\n- [ ] een\r\n- [ ] twee\r\n").unwrap();
        toggle(&file, 3, true).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("- [ ] een\r\n"));
        assert!(text.contains("- [x] twee"));
        assert!(text
            .split_inclusive('\n')
            .all(|line| line.ends_with("\r\n") || !line.ends_with('\n')));
        assert_eq!(text.matches("\r\n").count(), text.matches('\n').count());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_card_moves_by_replacing_the_tag() {
        let dir = std::env::temp_dir().join(format!("paneel-move-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("n.md");
        std::fs::write(&file, "- [ ] kaart #kb/todo [due:: 2026-12-01]\n").unwrap();
        set_column(&file, 0, "doing").unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.contains("#kb/doing"));
        assert!(!text.contains("#kb/todo"));
        assert!(text.contains("[due:: 2026-12-01]"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
