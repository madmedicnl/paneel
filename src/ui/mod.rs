//! The screen: one frame, drawn from the app state.

pub mod dashboard;
pub mod kanban;
pub mod notes;

use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph, Wrap};
use ratatui::Frame;
use unicode_width::UnicodeWidthStr;

use crate::app::{App, Input, InputKind, Mode};
use crate::theme::{self, Theme};
use crate::util;

pub fn draw(f: &mut Frame, app: &App) {
    let area = f.area();
    f.render_widget(
        Block::default().style(Style::default().bg(app.theme.base)),
        area,
    );
    if area.width < 60 || area.height < 18 {
        let text = vec![
            Line::from(Span::styled(
                "paneel",
                Style::default()
                    .fg(app.theme.accent)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(
                format!("{} × {}", area.width, area.height),
                app.theme.muted(),
            )),
            Line::from(Span::styled("minimaal 60 × 18", app.theme.faint())),
        ];
        f.render_widget(Paragraph::new(text).alignment(Alignment::Center), area);
        return;
    }

    let body = Rect {
        x: area.x,
        y: area.y,
        width: area.width,
        height: area.height - 1,
    };
    match app.mode {
        Mode::Dashboard => dashboard::draw(f, app, body),
        Mode::Notes => notes::draw(f, app, body),
        Mode::Kanban => kanban::draw(f, app, body),
    }

    let bar = Rect {
        x: area.x,
        y: area.y + area.height - 1,
        width: area.width,
        height: 1,
    };
    keybar(f, app, bar);

    if app.help {
        help(f, app);
    }
    if let Some(input) = &app.input {
        input_box(f, app, input);
    }
    if let Some(index) = app.settings {
        settings_box(f, app, index);
    }
    if let Some(question) = app.pending_question() {
        confirm_box(f, app, &question);
    }
}

/// A rounded panel. Returns the area inside the border.
pub fn panel(f: &mut Frame, area: Rect, title: &str, focused: bool, theme: &Theme) -> Rect {
    if area.width < 2 || area.height < 2 {
        return area;
    }
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(theme.border(focused))
        .title(Span::styled(format!(" {title} "), theme.title(focused)))
        .style(Style::default().bg(theme.base));
    let inner = block.inner(area);
    f.render_widget(block, area);
    inner
}

pub fn message(f: &mut Frame, area: Rect, app: &App, text: &str, style: Style) {
    let paragraph = Paragraph::new(Line::from(Span::styled(text.to_string(), style)))
        .style(Style::default().bg(app.theme.base));
    f.render_widget(paragraph, area);
}

fn keybar(f: &mut Frame, app: &App, area: Rect) {
    let theme = &app.theme;
    let width = area.width as usize;
    let compact = width < 90;
    let mut spans = Vec::new();
    let mut used = 0usize;

    for (index, mode) in [Mode::Dashboard, Mode::Notes, Mode::Kanban]
        .iter()
        .enumerate()
    {
        let active = *mode == app.mode;
        let title = if compact {
            match mode {
                Mode::Dashboard => "dash",
                Mode::Notes => "notitie",
                Mode::Kanban => "kanban",
            }
        } else {
            mode.title()
        };
        let chip = format!(" {} ", index + 1);
        let label = format!("{title} ");
        let chip_style = if active {
            theme.active_tab()
        } else {
            theme.key()
        };
        let label_style = if active {
            Style::default()
                .fg(theme.accent)
                .add_modifier(Modifier::BOLD)
        } else {
            theme.muted()
        };
        used += width_of(&chip) + width_of(&label);
        spans.push(Span::styled(chip, chip_style));
        spans.push(Span::styled(label, label_style));
    }
    spans.push(Span::styled("│ ", theme.faint()));
    used += 2;

    let status = format!(" {} · {} ", app.mail_age_text(), app.clock);
    let status_width = width_of(&status);

    let keys: &[(&str, &str)] = match app.mode {
        Mode::Dashboard => &[
            ("Esc/?", "toetsen"),
            ("j/k", "agents"),
            ("e", "post"),
            ("r", "ververs"),
        ],
        Mode::Notes => &[
            ("Esc/?", "toetsen"),
            ("Tab", "paneel"),
            ("Space", "taak"),
            ("e", "bewerk"),
            ("d", "weg"),
            ("c", "nieuw"),
            ("/", "zoek"),
            ("H", "klaar"),
        ],
        Mode::Kanban => &[
            ("Esc/?", "toetsen"),
            ("a", "nieuw"),
            ("h/l", "kolom"),
            ("H/L", "verplaats"),
            ("o", "klaar"),
            ("e", "bewerk"),
            ("d", "weg"),
        ],
    };
    for (key, label) in keys {
        let chip = format!(" {key} ");
        let text = format!("{label}  ");
        let need = width_of(&chip) + width_of(&text);
        if used + need + status_width + 1 > width {
            break;
        }
        used += need;
        spans.push(Span::styled(chip, theme.key()));
        spans.push(Span::styled(text, theme.muted()));
    }

    let room = width.saturating_sub(used);
    if room > 2 {
        spans.push(Span::raw(" ".repeat(room.saturating_sub(status_width))));
        if status_width <= room {
            spans.push(Span::styled(status, theme.status()));
        } else {
            spans.push(Span::styled(
                util::shorten(&status, room.saturating_sub(1)),
                theme.status(),
            ));
        }
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}

fn width_of(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

fn help(f: &mut Frame, app: &App) {
    let t = &app.theme;
    let lines = vec![
        help_section(t, "algemeen"),
        help_line(t, "q", "stoppen"),
        help_line(t, "1 / D", "dashboard"),
        help_line(t, "2 / N", "notities"),
        help_line(t, "3 / W", "kanban"),
        help_line(t, ",", "thema kiezen"),
        help_line(t, "r", "alles verversen (ook de post)"),
        help_line(t, "Esc / ?", "deze toetsen"),
        help_line(t, "j / k, ↑/↓, wiel", "door het paneel"),
        help_line(t, "g / G", "naar boven / onder"),
        Line::default(),
        help_section(t, "notities"),
        help_line(t, "Tab / Shift+Tab", "volgend / vorig paneel"),
        help_line(t, "Enter", "map open/dicht, notitie lezen"),
        help_line(t, "Space", "taak afvinken (takenpaneel)"),
        help_line(t, "e", "notitie in de editor (nano)"),
        help_line(t, "d", "notitie, map of taak verwijderen"),
        help_line(t, "c", "nieuwe notitie"),
        help_line(t, "T", "dagelijkse notitie"),
        help_line(t, "/", "zoeken op naam"),
        help_line(t, "H", "klare taken verbergen"),
        help_line(t, "PgUp / PgDn", "door het voorbeeld"),
        Line::default(),
        help_section(t, "kanban"),
        help_line(t, "a", "nieuwe kaart in deze kolom"),
        help_line(t, "h / l", "kolom"),
        help_line(t, "j / k", "kaart"),
        help_line(t, "H / L", "kaart verplaatsen"),
        help_line(t, "Space", "kaart afvinken"),
        help_line(t, "o", "klare kaarten verbergen"),
        help_line(t, "e", "notitie bewerken"),
        help_line(t, "d", "kaart verwijderen"),
        Line::default(),
        help_section(t, "dashboard"),
        help_line(t, "j / k", "door de agents"),
        help_line(t, "e / Enter", "letterbox openen"),
    ];
    let height = (lines.len() as u16 + 2)
        .min(f.area().height.saturating_sub(2))
        .max(6);
    let area = centered(f.area(), 76, height);
    f.render_widget(Clear, area);
    let inner = panel(
        f,
        area,
        "toetsen · Esc sluit · j/k scrolt",
        true,
        &app.theme,
    );
    f.render_widget(
        Paragraph::new(lines)
            .style(Style::default().bg(app.theme.mantle))
            .wrap(Wrap { trim: false })
            .scroll((app.help_scroll.min(u16::MAX as usize) as u16, 0)),
        inner,
    );
}

fn help_section(theme: &Theme, title: &str) -> Line<'static> {
    Line::from(Span::styled(
        title.to_uppercase(),
        Style::default()
            .fg(theme.accent2)
            .add_modifier(Modifier::BOLD),
    ))
}

fn help_line(theme: &Theme, key: &str, text: &str) -> Line<'static> {
    Line::from(vec![
        Span::styled(format!(" {key:<16}"), Style::default().fg(theme.peach)),
        Span::styled(text.to_string(), theme.muted()),
    ])
}

fn input_box(f: &mut Frame, app: &App, input: &Input) {
    let (title, hint) = match input.kind {
        InputKind::NewNote => ("nieuwe notitie", "Enter maakt hem · Esc annuleert"),
        InputKind::NewCard => ("nieuwe kaart", "Enter voegt toe · Esc annuleert"),
        InputKind::Search => ("zoeken", "Enter zoekt · Esc wist"),
    };
    let area = centered(f.area(), 62, 5);
    f.render_widget(Clear, area);
    let inner = panel(f, area, title, true, &app.theme);
    let lines = vec![
        Line::from(vec![
            Span::styled("› ", app.theme.accent()),
            Span::raw(input.buffer.clone()),
            Span::styled("▏", app.theme.accent()),
        ]),
        Line::from(Span::styled(hint, app.theme.faint())),
    ];
    f.render_widget(
        Paragraph::new(lines)
            .style(Style::default().bg(app.theme.base))
            .wrap(Wrap { trim: false }),
        inner,
    );
}

fn confirm_box(f: &mut Frame, app: &App, question: &str) {
    let area = centered(f.area(), 64, 5);
    f.render_widget(Clear, area);
    let inner = panel(f, area, "verwijderen", true, &app.theme);
    let lines = vec![
        Line::from(Span::styled(
            format!(" {question}?"),
            Style::default().fg(app.theme.red),
        )),
        Line::from(Span::styled(
            " Enter of y = ja · Esc of n = nee",
            app.theme.faint(),
        )),
    ];
    f.render_widget(
        Paragraph::new(lines)
            .style(Style::default().bg(app.theme.mantle))
            .wrap(Wrap { trim: false }),
        inner,
    );
}

fn settings_box(f: &mut Frame, app: &App, selected: usize) {
    let height = (theme::THEMES.len() + 6) as u16;
    let area = centered(f.area(), 64, height);
    f.render_widget(Clear, area);
    let inner = panel(f, area, "instellingen · thema", true, &app.theme);
    let mut lines = Vec::new();
    for (index, (id, title)) in theme::THEMES.iter().enumerate() {
        let current = *id == app.theme.name;
        let picked = index == selected;
        let base = if picked {
            app.theme.selected()
        } else if current {
            app.theme.accent()
        } else {
            app.theme.text_style()
        };
        lines.push(Line::from(vec![
            Span::styled(
                if current { " ● " } else { "   " },
                Style::default().fg(app.theme.accent),
            ),
            Span::styled(format!("{title:<22}"), base),
            Span::styled(*id, if picked { base } else { app.theme.faint() }),
        ]));
    }
    lines.push(Line::default());
    lines.push(Line::from(vec![
        Span::styled(" notities  ", app.theme.faint()),
        Span::styled(
            util::shorten(
                &app.cfg.notes.display().to_string(),
                (inner.width as usize).saturating_sub(12),
            ),
            app.theme.muted(),
        ),
    ]));
    lines.push(Line::from(vec![
        Span::styled(" editor    ", app.theme.faint()),
        Span::styled(app.cfg.editor.clone(), app.theme.muted()),
    ]));
    lines.push(Line::from(Span::styled(
        " j/k kiest · Enter past toe · Esc sluit",
        app.theme.faint(),
    )));
    f.render_widget(
        Paragraph::new(lines).style(Style::default().bg(app.theme.mantle)),
        inner,
    );
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width.saturating_sub(2)).max(10);
    let height = height.min(area.height.saturating_sub(2)).max(4);
    Rect {
        x: area.x + (area.width.saturating_sub(width)) / 2,
        y: area.y + (area.height.saturating_sub(height)) / 2,
        width,
        height,
    }
}

/// The clock in five block rows. A dashboard is looked at from a metre away,
/// and a 3×5 clock is the one thing that reads at that distance.
pub fn big_clock(text: &str) -> Vec<String> {
    let glyphs: Vec<&[&str; 5]> = text
        .chars()
        .map(|ch| match ch {
            '0' => &["███", "█ █", "█ █", "█ █", "███"],
            '1' => &["  █", "  █", "  █", "  █", "  █"],
            '2' => &["███", "  █", "███", "█  ", "███"],
            '3' => &["███", "  █", "███", "  █", "███"],
            '4' => &["█ █", "█ █", "███", "  █", "  █"],
            '5' => &["███", "█  ", "███", "  █", "███"],
            '6' => &["███", "█  ", "███", "█ █", "███"],
            '7' => &["███", "  █", "  █", "  █", "  █"],
            '8' => &["███", "█ █", "███", "█ █", "███"],
            '9' => &["███", "█ █", "███", "  █", "███"],
            ':' => &["   ", " █ ", "   ", " █ ", "   "],
            _ => &["   ", "   ", "   ", "   ", "   "],
        })
        .collect();
    (0..5)
        .map(|row| {
            let mut line = String::new();
            for (index, glyph) in glyphs.iter().enumerate() {
                if index > 0 {
                    line.push(' ');
                }
                line.push_str(glyph[row]);
            }
            line
        })
        .collect()
}

/// A selected row is a row, not a word: paint the rest of the line too.
pub fn fill_row(spans: &mut Vec<Span<'static>>, width: usize, theme: &Theme) {
    let used: usize = spans
        .iter()
        .map(|span| UnicodeWidthStr::width(span.content.as_ref()))
        .sum();
    if used < width {
        spans.push(Span::styled(
            " ".repeat(width - used),
            theme.selection_fill(),
        ));
    }
}

pub fn columns(area: Rect, parts: &[Constraint]) -> Vec<Rect> {
    Layout::default()
        .direction(Direction::Horizontal)
        .constraints(parts.to_vec())
        .split(area)
        .to_vec()
}

pub fn rows(area: Rect, parts: &[Constraint]) -> Vec<Rect> {
    Layout::default()
        .direction(Direction::Vertical)
        .constraints(parts.to_vec())
        .split(area)
        .to_vec()
}
