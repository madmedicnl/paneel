//! `paneel` — one screen for what is running, and for what you are working on.
//!
//! The dashboard, the notes, the tasks and the kanban board in one terminal
//! program. The layout and the keys follow lazymark; the panels that watch the
//! machine and the post come from paneel's own dashboard.

mod app;
mod config;
mod data;
mod markdown;
mod notes;
mod theme;
mod ui;
mod util;

use std::io::{self, Stdout};
use std::path::PathBuf;
use std::process::Command;

use anyhow::Result;
use crossterm::event::{self, Event};
use crossterm::event::{DisableMouseCapture, EnableMouseCapture};
use crossterm::execute;
use crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::backend::{CrosstermBackend, TestBackend};
use ratatui::style::{Color, Modifier};
use ratatui::Terminal;

use app::{Action, App, Mode};
use config::Config;

const USAGE: &str = "\
paneel — één scherm voor wat er loopt

gebruik: paneel [opties]

  --theme NAAM      een thema (zie --themes)
  --notes MAP       de map met notities
  --snapshot        één scherm naar de uitvoer tekenen en stoppen
  --size 120x40     de maat voor --snapshot
  --mode MODE       dashboard, notes of kanban (voor --snapshot)
  --mail            de post ook ophalen bij --snapshot
  --themes          de thema's opnoemen
  -h, --help        deze uitleg
";

struct Args {
    snapshot: bool,
    size: (u16, u16),
    mode: Option<Mode>,
    theme: Option<String>,
    notes: Option<PathBuf>,
    select: Option<String>,
    demo: bool,
    ansi: bool,
    keys: bool,
    mail: bool,
    settings: bool,
    help: bool,
    themes: bool,
}

impl Args {
    fn parse() -> Self {
        let mut args = Self {
            snapshot: false,
            size: (120, 40),
            mode: None,
            theme: None,
            notes: None,
            select: None,
            demo: false,
            ansi: false,
            keys: false,
            mail: false,
            settings: false,
            help: false,
            themes: false,
        };
        let mut items = std::env::args().skip(1);
        while let Some(item) = items.next() {
            match item.as_str() {
                "--snapshot" => args.snapshot = true,
                "--mail" => args.mail = true,
                "--demo" => args.demo = true,
                "--ansi" => args.ansi = true,
                "--keys" => args.keys = true,
                "--settings" => args.settings = true,
                "--themes" => args.themes = true,
                "-h" | "--help" => args.help = true,
                "--theme" => args.theme = items.next(),
                "--notes" => args.notes = items.next().map(PathBuf::from),
                "--select" => args.select = items.next(),
                "--size" => {
                    if let Some(value) = items.next() {
                        args.size = parse_size(&value).unwrap_or(args.size);
                    }
                }
                "--mode" => {
                    args.mode = match items.next().as_deref() {
                        Some("dashboard") => Some(Mode::Dashboard),
                        Some("notes") | Some("notities") => Some(Mode::Notes),
                        Some("kanban") => Some(Mode::Kanban),
                        _ => None,
                    };
                }
                _ => {}
            }
        }
        args
    }
}

fn parse_size(value: &str) -> Option<(u16, u16)> {
    let (width, height) = value.split_once(['x', 'X'])?;
    Some((width.trim().parse().ok()?, height.trim().parse().ok()?))
}

fn main() -> Result<()> {
    let args = Args::parse();
    if args.help {
        print_text(USAGE);
        return Ok(());
    }
    if args.themes {
        let mut text = String::new();
        for (id, title) in theme::THEMES {
            text.push_str(&format!("{id:<24} {title}\n"));
        }
        print_text(&text);
        return Ok(());
    }

    let mut cfg = Config::load();
    if let Some(notes) = args.notes.clone() {
        cfg.notes = notes;
    }
    if let Some(theme) = &args.theme {
        cfg.theme = theme.clone();
    }

    if args.snapshot {
        let mut app = if args.demo {
            App::demo(cfg)
        } else {
            App::offline(cfg)
        };
        if let Some(mode) = args.mode {
            app.mode = mode;
        }
        if let Some(select) = &args.select {
            if let Some(index) = app
                .tree
                .entries
                .iter()
                .position(|entry| entry.name.contains(select.as_str()))
            {
                app.note_sel = index;
            }
        }
        if args.mail {
            app.mail = data::mail::fetch();
            app.mail_age = Some(std::time::Duration::ZERO);
        }
        if args.keys {
            app.help = true;
            app.help_scroll = 0;
        }
        if args.settings {
            app.settings = Some(
                theme::THEMES
                    .iter()
                    .position(|(id, _)| *id == app.theme.name)
                    .unwrap_or(0),
            );
        }
        return snapshot(&app, args.size.0, args.size.1, args.ansi);
    }

    let mut app = App::new(cfg);
    let mut terminal = setup()?;
    let outcome = run(&mut app, &mut terminal);
    restore(&mut terminal)?;
    outcome
}

fn setup() -> Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut out = io::stdout();
    execute!(out, EnterAlternateScreen, EnableMouseCapture)?;
    Ok(Terminal::new(CrosstermBackend::new(out))?)
}

fn restore(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    Ok(())
}

fn suspend(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;
    Ok(())
}

fn resume(terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
    enable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        EnterAlternateScreen,
        EnableMouseCapture
    )?;
    terminal.clear()?;
    Ok(())
}

fn run(app: &mut App, terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> Result<()> {
    loop {
        terminal.draw(|frame| ui::draw(frame, app))?;
        if event::poll(app::TICK)? {
            match event::read()? {
                Event::Resize(_, _) => terminal.clear()?,
                Event::Key(key) => app.on_key(key),
                Event::Mouse(mouse) => app.on_mouse(mouse),
                _ => {}
            }
        }
        app.tick();
        match app.take_action() {
            Action::OpenMail => {
                suspend(terminal)?;
                let _ = open_mail();
                resume(terminal)?;
                app.refresh(true);
            }
            Action::Edit(path) => {
                suspend(terminal)?;
                let outcome = run_editor(&app.cfg.editor, &path);
                resume(terminal)?;
                match outcome {
                    Ok(()) => app.refresh(false),
                    Err(err) => app.status = format!("kon de editor niet starten: {err}"),
                }
            }
            Action::None => {}
        }
        if app.quit {
            break;
        }
    }
    Ok(())
}

fn mail_command() -> PathBuf {
    let local = util::home().join(".local/bin/lb");
    if local.is_file() {
        local
    } else {
        PathBuf::from("lb")
    }
}

fn open_mail() -> Result<()> {
    let status = Command::new(mail_command()).status()?;
    let _ = status;
    Ok(())
}

fn run_editor(editor: &str, path: &std::path::Path) -> Result<()> {
    let mut parts = editor.split_whitespace();
    let program = parts.next().unwrap_or("micro");
    let args: Vec<&str> = parts.collect();
    let name = std::path::Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or("");
    let is_micro = name == "micro" || name.starts_with("micro.");
    let has_theme = args
        .iter()
        .any(|arg| arg == &"-colorscheme" || arg.starts_with("-colorscheme="));
    let mut command = Command::new(program);
    // Micro has its own dark default; in paneel it follows the terminal the
    // same way the interface does. An explicit `-colorscheme` in the config
    // wins, so an operator who wants another theme can say so.
    if is_micro && !has_theme {
        command.args(["-colorscheme", "terminal"]);
    }
    let status = command.args(&args).arg(path).status()?;
    if !status.success() {
        anyhow::bail!("{program} stopte met {status}");
    }
    Ok(())
}

fn snapshot(app: &App, width: u16, height: u16, ansi: bool) -> Result<()> {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend)?;
    terminal.draw(|frame| ui::draw(frame, app))?;
    let buffer = terminal.backend().buffer();
    let mut text = String::new();
    for y in 0..height {
        let mut line = String::new();
        for x in 0..width {
            let cell = buffer.cell((x, y));
            if ansi {
                line.push_str("\x1b[0m");
                if let Some(cell) = cell {
                    if cell.fg != Color::Reset {
                        line.push_str(&sgr(cell.fg, true));
                    }
                    if cell.bg != Color::Reset {
                        line.push_str(&sgr(cell.bg, false));
                    }
                    if cell.modifier.contains(Modifier::BOLD) {
                        line.push_str("\x1b[1m");
                    }
                    if cell.modifier.contains(Modifier::ITALIC) {
                        line.push_str("\x1b[3m");
                    }
                    if cell.modifier.contains(Modifier::UNDERLINED) {
                        line.push_str("\x1b[4m");
                    }
                    if cell.modifier.contains(Modifier::CROSSED_OUT) {
                        line.push_str("\x1b[9m");
                    }
                    if cell.modifier.contains(Modifier::REVERSED) {
                        line.push_str("\x1b[7m");
                    }
                    line.push_str(cell.symbol());
                } else {
                    line.push(' ');
                }
            } else {
                line.push_str(cell.map(|cell| cell.symbol()).unwrap_or(" "));
            }
        }
        if ansi {
            line.push_str("\x1b[0m");
        }
        text.push_str(line.trim_end());
        text.push('\n');
    }
    print_text(&text);
    Ok(())
}

/// Writing to a closed pipe (`paneel --snapshot | head`) is not an error
/// worth a panic; it is the reader saying it has seen enough.
fn print_text(text: &str) {
    use std::io::Write;
    if let Err(err) = std::io::stdout().write_all(text.as_bytes()) {
        if err.kind() != std::io::ErrorKind::BrokenPipe {
            eprintln!("paneel: {err}");
        }
    }
}

fn sgr(color: Color, foreground: bool) -> String {
    match color {
        Color::Rgb(r, g, b) if foreground => format!("\x1b[38;2;{r};{g};{b}m"),
        Color::Rgb(r, g, b) => format!("\x1b[48;2;{r};{g};{b}m"),
        Color::Indexed(i) if foreground => format!("\x1b[38;5;{i}m"),
        Color::Indexed(i) => format!("\x1b[48;5;{i}m"),
        Color::Reset if foreground => "\x1b[39m".to_string(),
        Color::Reset => "\x1b[49m".to_string(),
        other if foreground => format!("\x1b[{}m", named(other, 30)),
        other => format!("\x1b[{}m", named(other, 40)),
    }
}

fn named(color: Color, base: u8) -> u8 {
    match color {
        Color::Black => base,
        Color::Red => base + 1,
        Color::Green => base + 2,
        Color::Yellow => base + 3,
        Color::Blue => base + 4,
        Color::Magenta => base + 5,
        Color::Cyan => base + 6,
        Color::Gray => base + 7,
        Color::DarkGray => base + 60,
        Color::LightRed => base + 61,
        Color::LightGreen => base + 62,
        Color::LightYellow => base + 63,
        Color::LightBlue => base + 64,
        Color::LightMagenta => base + 65,
        Color::LightCyan => base + 66,
        Color::White => base + 67,
        _ => base + 7,
    }
}
