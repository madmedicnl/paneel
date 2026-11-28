//! The dashboard: today, the post, the agents, the repositories, the machine.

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
    // One line per mounted disk, up to five; the machine block grows with
    // them instead of hiding the rest.
    let disk_rows = app.data.disks.len().clamp(1, 5) as u16;
    let machine_height = disk_rows + 2;
    let rows = if tall {
        rows(
            area,
            &[
                Constraint::Length(9),
                Constraint::Min(7),
                Constraint::Length(machine_height),
            ],
        )
    } else {
        rows(area, &[Constraint::Length(9), Constraint::Min(7)])
    };

    // The clock and the post at the top; what the agents are doing and the
    // repositories under them; the machine along the bottom. No task list:
    // this screen is an overview, not a workload.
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
    agents(f, app, middle[0]);
    repos(f, app, middle[1]);

    if tall {
        machine(f, app, rows[2]);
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
    let style = Style::default().bg(app.theme.base);
    if inner.width >= 86 {
        let cols = columns(
            inner,
            &[
                Constraint::Length(24),
                Constraint::Length(27),
                Constraint::Min(20),
            ],
        );
        f.render_widget(
            Paragraph::new(field(&app.theme, "load", &app.data.system.load)).style(style),
            cols[0],
        );
        f.render_widget(
            Paragraph::new(field(&app.theme, "geheugen", &app.data.system.memory)).style(style),
            cols[1],
        );
        let mut lines = Vec::new();
        if app.data.disks.is_empty() {
            lines.push(Line::from(Span::styled("geen schijven", app.theme.faint())));
        }
        for disk in app.data.disks.iter().take(inner.height as usize) {
            lines.push(machine_disk(app, disk, cols[2].width as usize));
        }
        f.render_widget(Paragraph::new(lines).style(style), cols[2]);
    } else {
        let mut lines = vec![
            field(&app.theme, "load", &app.data.system.load),
            field(&app.theme, "geheugen", &app.data.system.memory),
        ];
        if app.data.disks.is_empty() {
            lines.push(Line::from(Span::styled("geen schijven", app.theme.faint())));
        } else {
            let room = (inner.height as usize).saturating_sub(2);
            for disk in app.data.disks.iter().take(room) {
                lines.push(machine_disk(app, disk, inner.width as usize));
            }
        }
        f.render_widget(Paragraph::new(lines).style(style), inner);
    }
}

fn machine_disk(app: &App, disk: &Disk, width: usize) -> Line<'static> {
    let details = width >= 42;
    let reserved = 10 + 5 + if details { 14 } else { 0 };
    let bar_width = width.saturating_sub(reserved).clamp(4, 18);
    let label = if disk.mount == "/" {
        "/"
    } else {
        disk.mount.rsplit('/').next().unwrap_or(&disk.mount)
    };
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
            format!("{:<10}", util::shorten(label, 10)),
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

fn agents(f: &mut Frame, app: &App, area: ratatui::layout::Rect) {
    let title = format!("agents · {} actief", app.data.agents.len());
    let inner = panel(f, area, &title, false, &app.theme);
    if app.data.agents.is_empty() {
        message(f, inner, app, "geen agents actief", app.theme.faint());
        return;
    }
    let height = inner.height as usize;
    let top = if app.agent_scroll >= height {
        app.agent_scroll + 1 - height
    } else {
        0
    };
    let width = inner.width as usize;
    let name_width = 10.min(width.saturating_sub(12));
    let age_width = 8;
    let dir_width = width.saturating_sub(name_width + age_width + 4);
    let mut lines = Vec::new();
    for (index, agent) in app.data.agents.iter().enumerate().skip(top).take(height) {
        let selected = index == app.agent_scroll;
        let mut spans = vec![
            Span::styled("● ", Style::default().fg(app.theme.green)),
            Span::styled(
                format!(
                    "{:<name_width$}",
                    util::shorten(&agent.name, name_width),
                    name_width = name_width
                ),
                Style::default()
                    .fg(app.theme.accent)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw(" "),
            Span::styled(
                format!(
                    "{:<dir_width$}",
                    util::shorten(&agent.dir, dir_width),
                    dir_width = dir_width
                ),
                app.theme.muted(),
            ),
            Span::styled(format!("{:>age_width$}", agent.elapsed), app.theme.faint()),
        ];
        if selected {
            for span in &mut spans {
                span.style = app.theme.select(span.style);
            }
            fill_row(&mut spans, width, &app.theme);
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
