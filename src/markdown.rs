//! Markdown, drawn as terminal lines.
//!
//! The preview is a reading view, not an editor: headings, emphasis, lists,
//! task boxes, quotes, code, rules and simple tables are drawn; everything
//! that has no meaning on a terminal (HTML, images) is reduced to its text.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use unicode_width::UnicodeWidthStr;

use crate::theme::Theme;

pub fn render(text: &str, theme: &Theme) -> Vec<Line<'static>> {
    let text = strip_frontmatter(text);
    let text = clean_task_lines(text);
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_FOOTNOTES;
    let mut md = Md::new(theme);
    for event in Parser::new_ext(&text, options) {
        md.event(event);
    }
    md.finish()
}

/// A task line in the preview shows the task, not its bookkeeping: the board
/// tag and the date fields belong to the board and the task list.
fn clean_task_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for line in text.lines() {
        let lead = line.len() - line.trim_start().len();
        let trimmed = &line[lead..];
        let marker = trimmed.get(..6).unwrap_or("");
        let is_task = matches!(
            marker,
            "- [ ] "
                | "- [x] "
                | "- [X] "
                | "* [ ] "
                | "* [x] "
                | "* [X] "
                | "+ [ ] "
                | "+ [x] "
                | "+ [X] "
        );
        if is_task {
            out.push_str(&line[..lead]);
            out.push_str(marker);
            out.push_str(&crate::notes::strip_task_meta(&trimmed[6..]));
        } else {
            out.push_str(line);
        }
        out.push('\n');
    }
    out
}

fn strip_frontmatter(text: &str) -> &str {
    if !text.starts_with("---") {
        return text;
    }
    let mut lines = text.lines();
    if lines.next() != Some("---") {
        return text;
    }
    let mut offset = 4;
    for line in lines {
        offset += line.len() + 1;
        if line.trim() == "---" {
            return text.get(offset..).unwrap_or(text);
        }
    }
    text
}

struct ListState {
    ordered: bool,
    next: u64,
}

struct Md<'a> {
    theme: &'a Theme,
    out: Vec<Line<'static>>,
    cur: Vec<Span<'static>>,
    lists: Vec<ListState>,
    heading: bool,
    quote: bool,
    bold: bool,
    italic: bool,
    strike: bool,
    link: bool,
    code: bool,
    table: Vec<Vec<String>>,
    row: Vec<String>,
    cell: String,
    in_table: bool,
}

impl<'a> Md<'a> {
    fn new(theme: &'a Theme) -> Self {
        Self {
            theme,
            out: Vec::new(),
            cur: Vec::new(),
            lists: Vec::new(),
            heading: false,
            quote: false,
            bold: false,
            italic: false,
            strike: false,
            link: false,
            code: false,
            table: Vec::new(),
            row: Vec::new(),
            cell: String::new(),
            in_table: false,
        }
    }

    fn style(&self) -> Style {
        let mut style = Style::default().fg(self.theme.text);
        if self.heading {
            style = style.fg(self.theme.accent).add_modifier(Modifier::BOLD);
        }
        if self.quote {
            style = style.fg(self.theme.subtext);
        }
        if self.bold {
            style = style.add_modifier(Modifier::BOLD);
        }
        if self.italic {
            style = style.add_modifier(Modifier::ITALIC);
        }
        if self.strike {
            style = style.add_modifier(Modifier::CROSSED_OUT);
        }
        if self.link {
            style = style.fg(self.theme.blue).add_modifier(Modifier::UNDERLINED);
        }
        style
    }

    fn push(&mut self, text: &str, style: Style) {
        if text.is_empty() {
            return;
        }
        if self.cur.is_empty() && self.quote {
            self.cur.push(Span::styled(
                "│ ".to_string(),
                Style::default().fg(self.theme.overlay),
            ));
        }
        self.cur.push(Span::styled(text.to_string(), style));
    }

    fn flush(&mut self) {
        if self.cur.is_empty() {
            return;
        }
        let line = Line::from(std::mem::take(&mut self.cur));
        self.out.push(line);
    }

    fn blank(&mut self) {
        self.flush();
        let last_empty = self
            .out
            .last()
            .map(|line| line.spans.iter().all(|span| span.content.trim().is_empty()))
            .unwrap_or(true);
        if !last_empty {
            self.out.push(Line::default());
        }
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => {
                if self.in_table {
                    self.cell.push_str(&text);
                    return;
                }
                let style = if self.code {
                    Style::default()
                        .fg(self.theme.subtext)
                        .bg(self.theme.surface)
                } else {
                    self.style()
                };
                let mut first = true;
                for part in text.split('\n') {
                    if !first {
                        self.flush();
                    }
                    self.push(part, style);
                    first = false;
                }
            }
            Event::Code(text) => {
                let style = Style::default()
                    .fg(self.theme.yellow)
                    .bg(self.theme.surface);
                self.push(&text, style);
            }
            Event::TaskListMarker(done) => {
                let mark = if done { "☑ " } else { "☐ " };
                let style = if done {
                    Style::default().fg(self.theme.green)
                } else {
                    Style::default().fg(self.theme.overlay)
                };
                // A task item already has its list bullet: the box replaces
                // it, so the line reads "☑ taak", not "• ☑ taak".
                if let Some(last) = self.cur.last_mut() {
                    if last.content.ends_with("• ") {
                        let prefix = last.content.trim_end_matches("• ").to_string();
                        last.content = format!("{prefix}{mark}").into();
                        last.style = style;
                        return;
                    }
                }
                self.push(mark, style);
            }
            Event::SoftBreak => self.push(" ", Style::default()),
            Event::HardBreak => self.flush(),
            Event::Rule => {
                self.blank();
                self.out.push(Line::from(Span::styled(
                    "─".repeat(28),
                    Style::default().fg(self.theme.surface),
                )));
                self.out.push(Line::default());
            }
            Event::Html(_) | Event::InlineHtml(_) => {}
            Event::FootnoteReference(label) => {
                let style = Style::default().fg(self.theme.overlay);
                self.push(&format!("[^{label}]"), style);
            }
            Event::InlineMath(text) | Event::DisplayMath(text) => {
                let style = Style::default().fg(self.theme.teal);
                self.push(&text, style);
            }
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {
                self.flush();
                self.blank();
            }
            Tag::Heading { .. } => {
                self.blank();
                self.heading = true;
            }
            Tag::BlockQuote(_) => {
                self.blank();
                self.quote = true;
            }
            Tag::CodeBlock(kind) => {
                self.blank();
                self.code = true;
                if let CodeBlockKind::Fenced(language) = kind {
                    if !language.trim().is_empty() {
                        self.out.push(Line::from(Span::styled(
                            format!(" {language} "),
                            Style::default()
                                .fg(self.theme.overlay)
                                .bg(self.theme.surface),
                        )));
                    }
                }
            }
            Tag::List(start) => {
                let ordered = start.is_some();
                self.lists.push(ListState {
                    ordered,
                    next: start.unwrap_or(1),
                });
            }
            Tag::Item => {
                self.flush();
                let depth = self.lists.len().saturating_sub(1);
                let pad = "  ".repeat(depth);
                let mark = match self.lists.last_mut() {
                    Some(list) if list.ordered => {
                        let number = list.next;
                        list.next += 1;
                        format!("{number}. ")
                    }
                    _ => "• ".to_string(),
                };
                self.cur.push(Span::styled(
                    format!("{pad}{mark}"),
                    Style::default().fg(self.theme.accent),
                ));
            }
            Tag::Emphasis => self.italic = true,
            Tag::Strong => self.bold = true,
            Tag::Strikethrough => self.strike = true,
            Tag::Link { .. } => self.link = true,
            Tag::Image { .. } => {
                self.push("🖼 ", Style::default().fg(self.theme.overlay));
                self.italic = true;
            }
            Tag::Table(_) => {
                self.blank();
                self.in_table = true;
                self.table.clear();
            }
            Tag::TableHead | Tag::TableRow => {
                self.row.clear();
            }
            Tag::TableCell => self.cell.clear(),
            Tag::FootnoteDefinition(label) => {
                self.blank();
                self.push(
                    &format!("[^{label}] "),
                    Style::default().fg(self.theme.overlay),
                );
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.flush(),
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = false;
                self.blank();
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quote = false;
                self.blank();
            }
            TagEnd::CodeBlock => {
                self.flush();
                self.code = false;
                self.blank();
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
                if self.lists.is_empty() {
                    self.blank();
                }
            }
            TagEnd::Item => self.flush(),
            TagEnd::Emphasis => self.italic = false,
            TagEnd::Strong => self.bold = false,
            TagEnd::Strikethrough => self.strike = false,
            TagEnd::Link => self.link = false,
            TagEnd::Image => {
                self.italic = false;
                self.flush();
            }
            TagEnd::TableCell => {
                self.row.push(self.cell.trim().to_string());
                self.cell.clear();
            }
            TagEnd::TableRow | TagEnd::TableHead => {
                if !self.row.is_empty() {
                    self.table.push(std::mem::take(&mut self.row));
                }
            }
            TagEnd::Table => {
                self.flush();
                self.draw_table();
                self.in_table = false;
                self.blank();
            }
            TagEnd::FootnoteDefinition => {
                self.flush();
                self.blank();
            }
            _ => {}
        }
    }

    fn draw_table(&mut self) {
        if self.table.is_empty() {
            return;
        }
        let columns = self.table.iter().map(Vec::len).max().unwrap_or(0);
        let mut widths = vec![0usize; columns];
        for row in &self.table {
            for (index, cell) in row.iter().enumerate() {
                widths[index] = widths[index].max(UnicodeWidthStr::width(cell.as_str()));
            }
        }
        for (row_index, row) in self.table.iter().enumerate() {
            let mut spans = Vec::new();
            for (index, &width) in widths.iter().enumerate() {
                let cell = row.get(index).map(String::as_str).unwrap_or("");
                let padding = width.saturating_sub(UnicodeWidthStr::width(cell));
                spans.push(Span::styled(
                    format!("{cell}{}", " ".repeat(padding)),
                    Style::default().fg(self.theme.text),
                ));
                if index + 1 < columns {
                    spans.push(Span::styled(
                        " │ ".to_string(),
                        Style::default().fg(self.theme.surface),
                    ));
                }
            }
            self.out.push(Line::from(spans));
            if row_index == 0 {
                let rule = widths
                    .iter()
                    .map(|width| "─".repeat(*width))
                    .collect::<Vec<_>>()
                    .join("─┼─");
                self.out.push(Line::from(Span::styled(
                    rule,
                    Style::default().fg(self.theme.surface),
                )));
            }
        }
    }

    fn finish(mut self) -> Vec<Line<'static>> {
        self.flush();
        while self
            .out
            .last()
            .map(|line| line.spans.iter().all(|span| span.content.trim().is_empty()))
            .unwrap_or(false)
        {
            self.out.pop();
        }
        if self.out.is_empty() {
            self.out.push(Line::from(Span::styled(
                "deze notitie is leeg",
                Style::default().fg(self.theme.overlay),
            )));
        }
        self.out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme;

    fn plain(lines: &[Line<'_>]) -> String {
        lines
            .iter()
            .map(|line| {
                line.spans
                    .iter()
                    .map(|span| span.content.as_ref())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn headings_bold_and_lists_survive() {
        let text = "# Titel\n\nWat **vet** is en *schuin*.\n\n- een\n- twee\n";
        let out = plain(&render(text, &theme::by_name("nord")));
        assert!(out.contains("Titel"));
        assert!(out.contains("vet"));
        assert!(out.contains("schuin"));
        assert!(out.contains("• een"));
        assert!(out.contains("• twee"));
    }

    #[test]
    fn a_task_box_is_drawn() {
        let text = "- [x] klaar\n- [ ] nog niet\n";
        let out = plain(&render(text, &theme::by_name("nord")));
        assert!(out.contains("☑ klaar"));
        assert!(out.contains("☐ nog niet"));
        assert!(
            !out.contains("• ☑"),
            "geen bullet voor een taakvakje: {out}"
        );
    }

    #[test]
    fn frontmatter_is_not_shown() {
        let text = "---\ntags: [x]\n---\n\n# Echt\n";
        let out = plain(&render(text, &theme::by_name("nord")));
        assert!(!out.contains("tags"));
        assert!(out.contains("Echt"));
    }

    #[test]
    fn a_table_gets_columns_and_a_rule() {
        let text = "| a | b |\n|---|---|\n| 1 | 2 |\n";
        let out = plain(&render(text, &theme::by_name("nord")));
        assert!(out.contains("a │ b"));
        assert!(out.contains("─┼─"));
        assert!(out.contains("1 │ 2"));
    }
}
