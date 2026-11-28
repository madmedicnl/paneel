//! The kanban board: the same tasks, as columns.

use ratatui::layout::Constraint;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::App;
use crate::notes::Task;
use crate::ui::{columns, fill_row, message, panel};
use crate::util;

const CARD_HEIGHT: usize = 3;

pub fn draw(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let count = app.cfg.columns.len().max(1);
    let constraints: Vec<Constraint> = (0..count)
        .map(|_| Constraint::Ratio(1, count as u32))
        .collect();
    let rects = columns(area, &constraints);
    for (index, rect) in rects.iter().enumerate() {
        column(f, app, index, *rect);
    }
}

fn column(f: &mut Frame, app: &App, index: usize, area: ratatui::layout::Rect) {
    let Some(column) = app.cfg.columns.get(index) else {
        return;
    };
    let cards = app.kanban_cards(index);
    let title = format!("{} · {}", column.title, cards.len());
    let focused = index == app.kanban_col;
    let inner = panel(f, area, &title, focused, &app.theme);
    if cards.is_empty() {
        message(f, inner, app, "leeg", app.theme.faint());
        return;
    }

    let slots = (inner.height as usize / CARD_HEIGHT).max(1);
    let selected = if index == app.kanban_col {
        app.kanban_row
    } else {
        0
    };
    let top = if selected >= slots {
        (selected + 1 - slots) * CARD_HEIGHT
    } else {
        0
    };
    let width = inner.width as usize;
    let mut lines: Vec<Line> = Vec::new();
    let mut shown = 0usize;
    for (card_index, task) in cards.iter().enumerate().skip(top / CARD_HEIGHT) {
        if shown >= slots {
            break;
        }
        let is_selected = index == app.kanban_col && card_index == app.kanban_row;
        lines.push(card_line(app, task, is_selected, width));
        lines.push(meta_line(app, task, is_selected, width));
        lines.push(Line::default());
        shown += 1;
    }
    let left = cards.len().saturating_sub(shown + top / CARD_HEIGHT);
    if left > 0 {
        lines.push(Line::from(Span::styled(
            format!("+{left} meer"),
            app.theme.faint(),
        )));
    }
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.base)),
        inner,
    );
}

fn card_line(app: &App, task: &Task, selected: bool, width: usize) -> Line<'static> {
    let style = if selected {
        Style::default()
            .bg(app.theme.surface)
            .fg(app.theme.text)
            .add_modifier(Modifier::BOLD)
    } else if task.done {
        Style::default()
            .fg(app.theme.overlay)
            .add_modifier(Modifier::CROSSED_OUT)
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
        Span::styled(util::shorten(&task.text, width.saturating_sub(2)), style),
    ];
    if selected {
        fill_row(&mut spans, width, &app.theme);
    }
    Line::from(spans)
}

fn meta_line(app: &App, task: &Task, selected: bool, width: usize) -> Line<'static> {
    let note = task
        .path
        .file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    let mut spans = vec![Span::styled(
        format!(
            "  {}",
            util::shorten(&note, width.saturating_sub(9).min(14))
        ),
        app.theme.faint(),
    )];
    if let Some(due) = task.due {
        let colour = if task.done {
            app.theme.green
        } else {
            let today = chrono::Local::now().date_naive();
            if due < today {
                app.theme.red
            } else if (due - today).num_days() <= 3 {
                app.theme.yellow
            } else {
                app.theme.teal
            }
        };
        spans.push(Span::styled(
            format!(" {}", due.format("%d/%m")),
            Style::default().fg(colour),
        ));
    }
    if selected {
        for span in &mut spans {
            span.style = span.style.bg(app.theme.surface);
        }
        fill_row(&mut spans, width, &app.theme);
    }
    Line::from(spans)
}
