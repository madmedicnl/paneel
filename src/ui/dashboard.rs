//! The dashboard: today, the post, the machine, the queue, the repositories.

use ratatui::layout::Constraint;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use crate::app::App;
use crate::data::{Disk, Repo};
use crate::ui::{big_clock, columns, fill_row, message, panel, rows};
use crate::util;

pub fn draw(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let tall = area.height >= 23;
    let rows = if tall {
        rows(
            area,
            &[
                Constraint::Length(9),
                Constraint::Min(6),
                Constraint::Length(7),
            ],
        )
    } else {
        rows(area, &[Constraint::Length(9), Constraint::Min(7)])
    };

    // The clock is the one thing read from a metre away, so it gets the room
    // the machine used to take at the top; the machine moved to the bottom
    // right, where the disk panel was.
    let top_parts: Vec<Constraint> = if area.width >= 100 {
        vec![Constraint::Length(52), Constraint::Min(36)]
    } else if area.width >= 76 {
        vec![Constraint::Length(46), Constraint::Min(30)]
    } else {
        vec![Constraint::Length(34), Constraint::Min(24)]
    };
    let top = columns(rows[0], &top_parts);
    today(f, app, top[0]);
    post(f, app, top[1]);

    let middle = columns(rows[1], &[Constraint::Percentage(58), Constraint::Min(28)]);
    queue(f, app, middle[0]);
    repos(f, app, middle[1]);

    if tall {
        let bottom = columns(rows[2], &[Constraint::Percentage(58), Constraint::Min(28)]);
        waiting(f, app, bottom[0]);
        machine(f, app, bottom[1]);
    }
}

fn today(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let inner = panel(f, area, "vandaag", false, &app.theme);
    let local = big_clock(&app.clock);
    let utc = big_clock(&app.utc_clock);
    let accent = Style::default()
        .fg(app.theme.accent)
        .add_modifier(Modifier::BOLD);
    let utc_style = Style::default()
        .fg(app.theme.teal)
        .add_modifier(Modifier::BOLD);
    // Two clocks fit side by side from this width: 19 + 4 + 19 cells.
    let wide = inner.width >= 43;

    let mut lines = Vec::new();
    for row in 0..5 {
        let mut spans = vec![Span::styled(local[row].clone(), accent)];
        if wide {
            spans.push(Span::raw("    "));
            spans.push(Span::styled(utc[row].clone(), utc_style));
        }
        lines.push(Line::from(spans));
    }
    if wide {
        lines.push(Line::from(vec![
            Span::styled("lokaal", app.theme.faint()),
            Span::raw(" ".repeat(17)),
            Span::styled("UTC", app.theme.faint()),
        ]));
        lines.push(Line::from(vec![
            Span::styled(app.date.clone(), app.theme.muted()),
            Span::raw(" ".repeat(inner.width.saturating_sub(21) as usize)),
            Span::styled(app.week.clone(), app.theme.faint()),
        ]));
    } else {
        lines.push(Line::from(Span::styled(
            app.date.clone(),
            app.theme.muted(),
        )));
        lines.push(Line::from(Span::styled(
            format!("{} · UTC {}", app.week, app.utc_clock),
            app.theme.faint(),
        )));
    }
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.base)),
        inner,
    );
}

fn post(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let title = match (app.mail.unread, app.mail.fresh) {
        (Some(unread), Some(fresh)) => format!("post · {unread} ongelezen · {fresh} in 24 uur"),
        _ => "post".to_string(),
    };
    let inner = panel(f, area, &title, false, &app.theme);
    let mut lines = Vec::new();
    if let Some(problem) = &app.mail.problem {
        lines.push(Line::from(Span::styled(
            util::shorten(problem, inner.width as usize),
            Style::default().fg(app.theme.red),
        )));
    }
    if app.mail.recent.is_empty() {
        lines.push(Line::from(Span::styled(
            if app.cfg.mail {
                "nog niets opgehaald"
            } else {
                "post staat uit"
            },
            app.theme.faint(),
        )));
    } else {
        let room = inner.height as usize;
        for row in app.mail.recent.iter().take(room.max(1)) {
            let width = inner.width as usize;
            let from_width = 20.min(width.saturating_sub(12));
            let subject_width = width.saturating_sub(from_width + 8);
            lines.push(Line::from(vec![
                Span::styled(format!("{:<5} ", row.when), app.theme.faint()),
                Span::styled(
                    format!(
                        "{:<width$}",
                        util::shorten(&row.from, from_width),
                        width = from_width
                    ),
                    app.theme.accent(),
                ),
                Span::raw(" "),
                Span::styled(
                    util::shorten(&row.subject, subject_width),
                    Style::default().fg(app.theme.text),
                ),
            ]));
        }
    }
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.base)),
        inner,
    );
}

fn machine(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let title = format!("machine · up {}", app.data.system.uptime);
    let inner = panel(f, area, &title, false, &app.theme);
    let mut lines = vec![
        field(&app.theme, "load", &app.data.system.load),
        field(&app.theme, "geheugen", &app.data.system.memory),
    ];
    if app.data.disks.is_empty() {
        lines.push(Line::from(Span::styled("geen schijven", app.theme.faint())));
    } else {
        lines.push(Line::default());
        let room = (inner.height as usize).saturating_sub(3);
        for disk in app.data.disks.iter().take(room) {
            lines.push(machine_disk(app, disk, inner.width as usize));
        }
    }
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.base)),
        inner,
    );
}

fn machine_disk(app: &App, disk: &Disk, width: usize) -> Line<'static> {
    let details = width >= 38;
    let reserved = 6 + 5 + if details { 14 } else { 0 };
    let bar_width = width.saturating_sub(reserved).clamp(4, 18);
    let filled = (disk.percent as usize * bar_width) / 100;
    let colour = if disk.percent >= 90 {
        app.theme.red
    } else if disk.percent >= 75 {
        app.theme.yellow
    } else {
        app.theme.green
    };
    let mut spans = vec![
        Span::styled(
            format!("{:<6}", util::shorten(&disk.mount, 6)),
            app.theme.muted(),
        ),
        Span::styled("█".repeat(filled), Style::default().fg(colour)),
        Span::styled(
            "░".repeat(bar_width.saturating_sub(filled)),
            Style::default().fg(app.theme.surface),
        ),
        Span::styled(
            format!(" {:>3}%", disk.percent),
            Style::default().fg(colour),
        ),
    ];
    if details {
        spans.push(Span::styled(
            format!("  {} / {}", disk.used, disk.size),
            app.theme.faint(),
        ));
    }
    Line::from(spans)
}

fn field(theme: &crate::theme::Theme, label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!("{label:<9}"), theme.faint()),
        Span::styled(value.to_string(), theme.text_style()),
    ])
}

fn queue(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let title = format!(
        "wat er loopt · {} · {} open{}",
        app.data.todo_names,
        app.data.todos.len(),
        if app.data.waiting.is_empty() {
            String::new()
        } else {
            format!(", {} wachten", app.data.waiting.len())
        }
    );
    let inner = panel(f, area, &title, false, &app.theme);
    if app.data.todos.is_empty() {
        message(
            f,
            inner,
            app,
            "niets in de queue",
            Style::default().fg(app.theme.green),
        );
        return;
    }
    let height = inner.height as usize;
    let selected = app.queue_scroll;
    let top = if selected >= height {
        selected + 1 - height
    } else {
        0
    };
    let mut lines = Vec::new();
    for (index, task) in app.data.todos.iter().enumerate().skip(top).take(height) {
        let style = if index == selected {
            app.theme.selected()
        } else {
            Style::default().fg(app.theme.text)
        };
        let mut spans = vec![
            Span::styled(
                if index == selected { "▸ " } else { "  " },
                if index == selected {
                    app.theme.select(app.theme.accent())
                } else {
                    app.theme.accent()
                },
            ),
            Span::styled(
                util::shorten(&task.text, inner.width.saturating_sub(3) as usize),
                style,
            ),
        ];
        if index == selected {
            fill_row(&mut spans, inner.width as usize, &app.theme);
        }
        lines.push(Line::from(spans));
    }
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.base)),
        inner,
    );
}

fn repos(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let inner = panel(f, area, "projecten", false, &app.theme);
    if app.data.repos.is_empty() {
        message(f, inner, app, "geen repositories", app.theme.faint());
        return;
    }
    let mut lines = Vec::new();
    let room = (inner.height as usize) / 2;
    for repo in app.data.repos.iter().take(room.max(1)) {
        lines.push(repo_head(app, repo, inner.width as usize));
        lines.push(Line::from(Span::styled(
            format!(
                "   {}",
                util::shorten(&repo.last, inner.width.saturating_sub(4) as usize)
            ),
            app.theme.faint(),
        )));
    }
    let left = app.data.repos.len().saturating_sub(room.max(1));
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

fn repo_head(app: &App, repo: &Repo, width: usize) -> Line<'static> {
    let name_width = 10.min(width.saturating_sub(8));
    let branch_width = 10.min(width.saturating_sub(10));
    let mut spans = vec![
        Span::styled(
            format!(
                "{:<name_width$}",
                util::shorten(&repo.name, name_width),
                name_width = name_width
            ),
            Style::default()
                .fg(app.theme.text)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(
            format!(
                "{:<branch_width$}",
                util::shorten(&repo.branch, branch_width),
                branch_width = branch_width
            ),
            Style::default().fg(app.theme.teal),
        ),
    ];
    if repo.dirty > 0 {
        spans.push(Span::styled(
            format!("±{}", repo.dirty),
            Style::default().fg(app.theme.yellow),
        ));
    }
    if repo.ahead > 0 {
        spans.push(Span::styled(
            format!(" ↑{}", repo.ahead),
            Style::default().fg(app.theme.green),
        ));
    }
    if repo.behind > 0 {
        spans.push(Span::styled(
            format!(" ↓{}", repo.behind),
            Style::default().fg(app.theme.red),
        ));
    }
    if repo.dirty == 0 && repo.ahead == 0 && repo.behind == 0 {
        spans.push(Span::styled(" schoon", app.theme.faint()));
    }
    Line::from(spans)
}

fn waiting(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let title = format!(
        "wacht op iemand · {} · {}",
        app.data.waiting.len(),
        app.data.todo_names
    );
    let inner = panel(f, area, &title, false, &app.theme);
    if app.data.waiting.is_empty() {
        message(
            f,
            inner,
            app,
            "niemand — alles ligt bij jou",
            Style::default().fg(app.theme.green),
        );
        return;
    }
    let lines: Vec<Line> = app
        .data
        .waiting
        .iter()
        .take(inner.height as usize)
        .map(|task| {
            Line::from(vec![
                Span::styled("· ", app.theme.faint()),
                Span::styled(
                    util::shorten(&task.text, inner.width.saturating_sub(3) as usize),
                    app.theme.muted(),
                ),
            ])
        })
        .collect();
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.base)),
        inner,
    );
}
