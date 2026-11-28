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
        print!("{USAGE}");
        return Ok(());
    }
    if args.themes {
        for (id, title) in theme::THEMES {
            println!("{id:<24} {title}");
        }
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
        let mut app = App::offline(cfg);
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
        if args.settings {
            app.settings = Some(
                theme::THEMES
                    .iter()
                    .position(|(id, _)| *id == app.theme.name)
                    .unwrap_or(0),
            );
        }
        return snapshot(&app, args.size.0, args.size.1);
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
    let status = Command::new(program).args(&args).arg(path).status()?;
    if !status.success() {
        anyhow::bail!("{program} stopte met {status}");
    }
    Ok(())
}

fn snapshot(app: &App, width: u16, height: u16) -> Result<()> {
    let backend = TestBackend::new(width, height);
    let mut terminal = Terminal::new(backend)?;
    terminal.draw(|frame| ui::draw(frame, app))?;
    let buffer = terminal.backend().buffer();
    for y in 0..height {
        let mut line = String::new();
        for x in 0..width {
            line.push_str(buffer.cell((x, y)).map(|cell| cell.symbol()).unwrap_or(" "));
        }
        println!("{}", line.trim_end());
    }
    Ok(())
}
