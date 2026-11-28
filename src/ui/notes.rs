//! The notes mode: the tree on the left, the tasks under it, the note on the
//! right.

use ratatui::layout::Constraint;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{App, Focus};
use crate::notes::Task;
use crate::ui::{columns, fill_row, message, panel, rows};
use crate::util;

pub fn draw(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let left_width = if area.width >= 92 { 40 } else { 47 };
    let cols = columns(
        area,
        &[Constraint::Percentage(left_width), Constraint::Min(28)],
    );
    let left = rows(cols[0], &[Constraint::Percentage(56), Constraint::Min(5)]);
    tree(f, app, left[0]);
    tasks(f, app, left[1]);
    preview(f, app, cols[1]);
}

fn tree(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let title = if app.search.is_empty() {
        format!("notities · {}", app.tree.entries.len())
    } else {
        format!("notities · “{}”", util::shorten(&app.search, 18))
    };
    let inner = panel(f, area, &title, app.focus == Focus::Notes, &app.theme);
    if app.tree.entries.is_empty() {
        message(
            f,
            inner,
            app,
            if app.search.is_empty() {
                "geen notities — c maakt er een"
            } else {
                "niets gevonden"
            },
            app.theme.faint(),
        );
        return;
    }
    let height = inner.height as usize;
    let top = top_for(app.note_sel, height);
    let width = inner.width as usize;
    let mut lines = Vec::new();
    for (index, entry) in app.tree.entries.iter().enumerate().skip(top).take(height) {
        let selected = index == app.note_sel;
        let indent = "  ".repeat(entry.depth.min(8));
        let icon = if entry.is_dir {
            if app.collapsed.contains(&entry.path) {
                "▸ "
            } else {
                "▾ "
            }
        } else {
            "· "
        };
        let mut spans = vec![
            Span::styled(
                if selected { "▌ " } else { "  " },
                Style::default().fg(app.theme.accent),
            ),
            Span::raw(indent),
            Span::styled(
                icon.to_string(),
                Style::default().fg(if entry.is_dir {
                    app.theme.accent2
                } else {
                    app.theme.overlay
                }),
            ),
            Span::styled(
                util::shorten(
                    &entry.name,
                    width.saturating_sub(6 + entry.depth.min(8) * 2),
                ),
                if selected {
                    app.theme.selected()
                } else if entry.is_dir {
                    Style::default()
                        .fg(app.theme.subtext)
                        .add_modifier(Modifier::BOLD)
                } else {
                    Style::default().fg(app.theme.text)
                },
            ),
        ];
        if selected {
            // The selection is one row, not one word: paint the whole line.
            for span in &mut spans {
                span.style = span.style.bg(app.theme.surface);
            }
            spans[0].style = Style::default()
                .bg(app.theme.surface)
                .fg(app.theme.accent)
                .add_modifier(Modifier::BOLD);
            fill_row(&mut spans, width, &app.theme);
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.base)),
        inner,
    );
}

fn tasks(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let visible = app.tasks_visible();
    let title = format!("taken · {}", visible.len());
    let inner = panel(f, area, &title, app.focus == Focus::Tasks, &app.theme);
    if visible.is_empty() {
        message(
            f,
            inner,
            app,
            if app.hide_done {
                "geen open taken"
            } else {
                "geen taken in de notities"
            },
            Style::default().fg(app.theme.green),
        );
        return;
    }
    let height = inner.height as usize;
    let top = top_for(app.task_sel, height);
    let width = inner.width as usize;
    let mut lines = Vec::new();
    for (index, task) in visible.iter().enumerate().skip(top).take(height) {
        let selected = index == app.task_sel;
        let done_style = Style::default().fg(app.theme.overlay);
        let text_style = if task.done {
            done_style.add_modifier(Modifier::CROSSED_OUT)
        } else {
            Style::default().fg(app.theme.text)
        };
        let mut spans = vec![
            Span::styled(
                if selected { "▌ " } else { "  " },
                if selected {
                    Style::default().fg(app.theme.accent).bg(app.theme.surface)
                } else {
                    Style::default().fg(app.theme.accent)
                },
            ),
            Span::styled(
                if task.done { "☑ " } else { "☐ " },
                Style::default().fg(if task.done {
                    app.theme.green
                } else {
                    app.theme.overlay
                }),
            ),
        ];
        let badge = task.due.map(|date| (date, due_style(app, task)));
        let badge_width = badge.map(|_| 7).unwrap_or(0);
        spans.push(Span::styled(
            util::shorten(&task.text, width.saturating_sub(4 + badge_width)),
            if selected {
                text_style
                    .bg(app.theme.surface)
                    .add_modifier(Modifier::BOLD)
            } else {
                text_style
            },
        ));
        if let Some((date, style)) = badge {
            spans.push(Span::styled(
                format!(" {:>5}", date.format("%d/%m")),
                if selected {
                    style.bg(app.theme.surface)
                } else {
                    style
                },
            ));
        }
        if selected {
            fill_row(&mut spans, width, &app.theme);
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.base)),
        inner,
    );
}

fn due_style(app: &App, task: &Task) -> Style {
    let today = chrono::Local::now().date_naive();
    if task.done {
        return Style::default().fg(app.theme.green);
    }
    match task.due {
        Some(date) if date < today => Style::default().fg(app.theme.red),
        Some(date) if (date - today).num_days() <= 3 => Style::default().fg(app.theme.yellow),
        _ => Style::default().fg(app.theme.teal),
    }
}

fn preview(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let title = app
        .selected_note()
        .map(|path| {
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string()
        })
        .unwrap_or_else(|| "voorbeeld".to_string());
    let inner = panel(f, area, &title, app.focus == Focus::Preview, &app.theme);
    let lines = app.preview_lines();
    let paragraph = Paragraph::new(lines)
        .style(Style::default().bg(app.theme.base))
        .wrap(Wrap { trim: false })
        .scroll((app.preview_scroll.min(u16::MAX as usize) as u16, 0));
    f.render_widget(paragraph, inner);
}

fn top_for(selected: usize, height: usize) -> usize {
    if height == 0 {
        0
    } else if selected >= height {
        selected + 1 - height
    } else {
        0
    }
}
