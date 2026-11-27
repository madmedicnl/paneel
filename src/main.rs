//! `paneel` — one screen for what is running.
//!
//! The clock, the post that needs reading, the open work in the queue, the
//! state of the repositories and of the machine. Each panel is cheap; the one
//! thing that is not, the mail server, is asked on a thread of its own so a
//! slow IMAP connection never freezes the screen.

use std::io::{self, Stdout};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use ratatui::backend::CrosstermBackend;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::crossterm::execute;
use ratatui::crossterm::terminal::{
    disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen,
};
use ratatui::layout::{Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph, Wrap};
use ratatui::{Frame, Terminal};

/// How often the screen is redrawn, and how often the drums are beaten.
const TICK: Duration = Duration::from_millis(500);
/// The post is the one thing worth a network round trip, and it is here for the
/// overview: five minutes is the pace.
const MAIL_EVERY: Duration = Duration::from_secs(300);
/// Everything else is local and cheap, so it is kept current: the repositories,
/// the queue, the log and the machine every five seconds.
const CHEAP_EVERY: Duration = Duration::from_secs(5);

fn main() -> anyhow_lite::Result<()> {
    let config = Config::load();
    let mut app = App::new(config);
    let mut terminal = setup()?;
    let outcome = app.run(&mut terminal);
    restore()?;
    outcome
}

/// The tiny error plumbing this program needs — one type, no dependency.
mod anyhow_lite {
    pub type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
}

fn setup() -> anyhow_lite::Result<Terminal<CrosstermBackend<Stdout>>> {
    enable_raw_mode()?;
    let mut out = io::stdout();
    execute!(out, EnterAlternateScreen)?;
    Ok(Terminal::new(CrosstermBackend::new(out))?)
}

fn restore() -> anyhow_lite::Result<()> {
    disable_raw_mode()?;
    execute!(io::stdout(), LeaveAlternateScreen)?;
    Ok(())
}

/// What the operator asked to look at: which repositories, which queues.
struct Config {
    repos: Vec<PathBuf>,
    todos: Vec<TodoSource>,
}

/// A queue file with the heading its open items live under.
struct TodoSource {
    path: PathBuf,
    heading: String,
    name: String,
}

impl Config {
    fn load() -> Self {
        let home = home();
        let path = home.join(".config/paneel/config.toml");
        let text = std::fs::read_to_string(&path).unwrap_or_default();

        let mut repos = Vec::new();
        let mut todos = Vec::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            match line.split_once('=') {
                Some((key, value)) => {
                    let value = value.trim().trim_matches('"');
                    match key.trim() {
                        "repo" => repos.push(home.join(value)),
                        // `todo = <file> :: <heading>:: <name>` — the heading
                        // separates "what is open" from "what is waiting".
                        "todo" => {
                            let (file, rest) = value.split_once("::").unwrap_or((value, ""));
                            let (heading, name) = rest.split_once("::").unwrap_or((rest, ""));
                            todos.push(TodoSource {
                                path: home.join(file.trim()),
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
                        _ => {}
                    }
                }
                None => {}
            }
        }
        if repos.is_empty() {
            for name in ["sdrcrow", "letterbox", "sdrmagpie", "peepin"] {
                let path = home.join(name);
                if path.is_dir() {
                    repos.push(path);
                }
            }
        }
        if todos.is_empty() {
            let path = home.join("sdrcrow/docs/internal/TODO.md");
            if path.is_file() {
                todos.push(TodoSource {
                    path,
                    heading: "Now".to_string(),
                    name: "SDRCrow".to_string(),
                });
            }
        }
        Self { repos, todos }
    }
}

fn home() -> PathBuf {
    std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

// ---------------------------------------------------------------------------
// What is on the screen

struct App {
    config: Config,
    quit: bool,
    scroll: usize,
    mail: Mail,
    mail_rx: Receiver<Mail>,
    mail_tx: Sender<Mail>,
    mail_busy: bool,
    last_mail: Option<Instant>,
    last_cheap: Instant,
    repos: Vec<Repo>,
    todos: Vec<Task>,
    waiting: Vec<Task>,
    disks: Vec<Disk>,
    system: System,
    todo_names: String,
}

/// The post, as last heard.
#[derive(Default, Clone)]
struct Mail {
    unread: Option<usize>,
    fresh: Option<usize>,
    recent: Vec<String>,
    problem: Option<String>,
}

struct Repo {
    name: String,
    branch: String,
    dirty: usize,
    ahead: i64,
    behind: i64,
    last: String,
}

struct Task {
    text: String,
}

struct System {
    load: String,
    memory: String,
    uptime: String,
}

/// One mounted filesystem as `df` reports it.
struct Disk {
    mount: String,
    used: String,
    size: String,
    percent: u8,
}

impl App {
    fn new(config: Config) -> Self {
        let (mail_tx, mail_rx) = channel();
        Self {
            config,
            quit: false,
            scroll: 0,
            mail: Mail::default(),
            mail_rx,
            mail_tx,
            mail_busy: false,
            last_mail: None,
            last_cheap: Instant::now(),
            repos: Vec::new(),
            todos: Vec::new(),
            waiting: Vec::new(),
            disks: Vec::new(),
            system: System {
                load: "—".into(),
                memory: "—".into(),
                uptime: "—".into(),
            },
            todo_names: String::new(),
        }
    }

    fn run(&mut self, terminal: &mut Terminal<CrosstermBackend<Stdout>>) -> anyhow_lite::Result<()> {
        self.refresh(false);
        let mut size = terminal.size()?;
        loop {
            // The events are the first warning of a new size, not the only one:
            // a terminal that shrank without an event still has to be repainted
            // from a clean screen, or the old, wider drawing stays underneath.
            let now = terminal.size()?;
            if now != size {
                size = now;
                terminal.clear()?;
            }
            terminal.draw(|frame| self.draw(frame))?;
            if event::poll(TICK)? {
                match event::read()? {
                    Event::Resize(_, _) => {
                        terminal.clear()?;
                        self.refresh(false);
                    }
                    Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                        KeyCode::Char('q') | KeyCode::Esc => self.quit = true,
                        KeyCode::Char('r') => {
                            // A forced refresh repaints from a clean screen:
                            // `r` is also what a person presses when the
                            // terminal did something odd to the picture.
                            terminal.clear()?;
                            self.refresh(true);
                        }
                        KeyCode::Down | KeyCode::Char('j') => self.scroll += 1,
                        KeyCode::Up | KeyCode::Char('k') => {
                            self.scroll = self.scroll.saturating_sub(1)
                        }
                        _ => {}
                    },
                    _ => {}
                }
            }
            // The cheap panels follow the machine; the mail follows its own
            // slower clock, unless `r` asked for it now.
            if self.last_cheap.elapsed() > CHEAP_EVERY {
                self.refresh(false);
            }
            if let Ok(mail) = self.mail_rx.try_recv() {
                // A failed attempt keeps what was last known: an old count is
                // truer than a blank one.
                if mail.unread.is_none() && mail.recent.is_empty() {
                    let problem = mail.problem;
                    self.mail.problem = problem;
                    self.mail_busy = false;
                    self.last_mail = Some(Instant::now());
                    continue;
                }
                self.mail = mail;
                self.mail_busy = false;
                self.last_mail = Some(Instant::now());
            }
            if self.quit {
                break;
            }
        }
        Ok(())
    }

    /// Re-read what is cheap, and ask the slow one on a thread when it is due.
    fn refresh(&mut self, force_mail: bool) {
        self.repos = self.config.repos.iter().map(|path| look_at_repo(path)).collect();
        (self.todos, self.waiting) = read_tasks(&self.config.todos);
        self.disks = read_disks();
        self.todo_names = self
            .config
            .todos
            .iter()
            .map(|source| source.name.clone())
            .collect::<Vec<_>>()
            .join(" · ");
        if self.todos.is_empty() {
            self.scroll = 0;
        } else {
            self.scroll = self.scroll.min(self.todos.len().saturating_sub(1));
        }
        self.system = read_system();
        self.last_cheap = Instant::now();
        let wait = if self.mail.problem.is_some() {
            Duration::from_secs(60)
        } else {
            MAIL_EVERY
        };
        let due = self
            .last_mail
            .map(|at| at.elapsed() > wait)
            .unwrap_or(true);
        if (due || force_mail) && !self.mail_busy {
            self.ask_for_mail();
        }
    }

    fn ask_for_mail(&mut self) {
        self.mail_busy = true;
        let tx = self.mail_tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(fetch_mail());
        });
    }

    fn draw(&mut self, frame: &mut Frame) {
        let area = frame.area();
        let wide = area.width >= 100;
        let medium = area.width >= 78;

        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([
                Constraint::Length(7),
                Constraint::Min(6),
                Constraint::Length(1),
            ])
            .split(area);

        // A panel that does not fit is not drawn squeezed: it is left out, so
        // what is on screen is always readable.
        let top = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(if wide {
                vec![
                    Constraint::Length(22),
                    Constraint::Length(32),
                    Constraint::Min(24),
                ]
            } else {
                vec![Constraint::Length(22), Constraint::Min(20)]
            })
            .split(rows[0]);
        self.draw_clock(frame, top[0]);
        if wide {
            self.draw_system(frame, top[1]);
            self.draw_recent(frame, top[2]);
        } else {
            self.draw_recent(frame, top[1]);
        }

        if medium {
            let middle = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(58), Constraint::Min(30)])
                .split(rows[1]);
            let left = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(10), Constraint::Length(7)])
                .split(middle[0]);
            let right = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(10), Constraint::Length(7)])
                .split(middle[1]);
            self.draw_tasks(frame, left[0]);
            self.draw_waiting(frame, left[1]);
            self.draw_repos(frame, right[0]);
            self.draw_disks(frame, right[1]);
        } else {
            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(8), Constraint::Length(7)])
                .split(rows[1]);
            self.draw_tasks(frame, rows[0]);
            self.draw_waiting(frame, rows[1]);
        }

        self.draw_status(frame, rows[2]);
    }

    fn draw_clock(&self, frame: &mut Frame, area: Rect) {
        let now = stamp();
        let lines = vec![
            Line::from(Span::styled(
                now.clock,
                Style::default()
                    .fg(Color::Yellow)
                    .add_modifier(Modifier::BOLD),
            )),
            Line::from(Span::styled(now.date, Style::default().fg(Color::Gray))),
            Line::from(Span::styled(now.week, Style::default().fg(Color::DarkGray))),
        ];
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(" vandaag ")),
            area,
        );
    }

    fn draw_system(&self, frame: &mut Frame, area: Rect) {
        let lines = vec![
            Line::from(vec![
                Span::styled("load  ", Style::default().fg(Color::DarkGray)),
                Span::raw(self.system.load.clone()),
            ]),
            Line::from(vec![
                Span::styled("geheugen ", Style::default().fg(Color::DarkGray)),
                Span::raw(self.system.memory.clone()),
            ]),
        ];
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(format!(
                " machine · up {} ",
                self.system.uptime
            ))),
            area,
        );
    }

    fn draw_recent(&self, frame: &mut Frame, area: Rect) {
        let lines: Vec<Line> = if self.mail.recent.is_empty() {
            vec![Line::from(Span::styled(
                "…",
                Style::default().fg(Color::DarkGray),
            ))]
        } else {
            self.mail
                .recent
                .iter()
                .take(5)
                .map(|line| Line::from(Span::raw(shorten(line, area.width.saturating_sub(3) as usize))))
                .collect()
        };
        let title = match (self.mail.unread, self.mail.fresh) {
            (Some(unread), Some(fresh)) => format!(" post · {unread} ongelezen · {fresh} in 24 uur "),
            _ => " post ".to_string(),
        };
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(title)),
            area,
        );
    }

    fn draw_tasks(&self, frame: &mut Frame, area: Rect) {
        // What fits is what is shown: a queue of forty is a wall, and a wall
        // is not an overview.
        let room = (area.height.saturating_sub(2) as usize).min(10).max(1);
        let lines: Vec<Line> = if self.todos.is_empty() {
            vec![Line::from(Span::styled(
                "niets in de queue",
                Style::default().fg(Color::Green),
            ))]
        } else {
            let shown: Vec<Line> = self
                .todos
                .iter()
                .skip(self.scroll)
                .take(room.saturating_sub(1).max(1))
                .map(|task| {
                    let width = area.width.saturating_sub(4) as usize;
                    Line::from(Span::raw(shorten(&task.text, width)))
                })
                .collect();
            let mut shown = shown;
            let left = self.todos.len().saturating_sub(self.scroll + shown.len());
            if left > 0 {
                shown.push(Line::from(Span::styled(
                    format!("+{left} meer — j/k scrolt"),
                    Style::default().fg(Color::DarkGray),
                )));
            }
            shown
        };
        let title = format!(
            " wat er loopt · {} · {} open{} ",
            self.todo_names,
            self.todos.len(),
            if !self.waiting.is_empty() {
                format!(", {} wachten", self.waiting.len())
            } else {
                String::new()
            }
        );
        frame.render_widget(
            Paragraph::new(lines)
                .block(Block::bordered().title(title))
                .wrap(Wrap { trim: true }),
            area,
        );
    }

    fn draw_waiting(&self, frame: &mut Frame, area: Rect) {
        let lines: Vec<Line> = if self.waiting.is_empty() {
            vec![Line::from(Span::styled(
                "niemand — alles ligt bij jou",
                Style::default().fg(Color::Green),
            ))]
        } else {
            self.waiting
                .iter()
                .take(area.height.saturating_sub(2) as usize)
                .map(|task| {
                    Line::from(Span::raw(shorten(
                        &task.text,
                        area.width.saturating_sub(3) as usize,
                    )))
                })
                .collect()
        };
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(format!(
                " wacht op iemand · {} ",
                self.waiting.len()
            ))),
            area,
        );
    }

    fn draw_disks(&self, frame: &mut Frame, area: Rect) {
        let mut lines: Vec<Line> = Vec::new();
        for disk in &self.disks {
            let width = (area.width.saturating_sub(14) as usize).min(18).max(6);
            let filled = (disk.percent as usize * width) / 100;
            let colour = if disk.percent >= 90 {
                Color::Red
            } else if disk.percent >= 75 {
                Color::Yellow
            } else {
                Color::Green
            };
            lines.push(Line::from(vec![
                Span::styled(
                    format!("{:<6}", shorten(&disk.mount, 6)),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled("█".repeat(filled), Style::default().fg(colour)),
                Span::styled(
                    "░".repeat(width.saturating_sub(filled)),
                    Style::default().fg(Color::DarkGray),
                ),
                Span::styled(
                    format!(" {:>3}%", disk.percent),
                    Style::default().fg(colour),
                ),
            ]));
            lines.push(Line::from(Span::styled(
                format!("       {} van {}", disk.used, disk.size),
                Style::default().fg(Color::DarkGray),
            )));
        }
        if lines.is_empty() {
            lines.push(Line::from(Span::styled(
                "…",
                Style::default().fg(Color::DarkGray),
            )));
        }
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(" schijf ")),
            area,
        );
    }

    fn draw_repos(&self, frame: &mut Frame, area: Rect) {
        let mut lines = Vec::new();
        for repo in &self.repos {
            let mut marks = Vec::new();
            if repo.dirty > 0 {
                marks.push(Span::styled(
                    format!("±{}", repo.dirty),
                    Style::default().fg(Color::Yellow),
                ));
            }
            if repo.ahead > 0 {
                marks.push(Span::styled(
                    format!("↑{}", repo.ahead),
                    Style::default().fg(Color::Green),
                ));
            }
            if repo.behind > 0 {
                marks.push(Span::styled(
                    format!("↓{}", repo.behind),
                    Style::default().fg(Color::Red),
                ));
            }
            if marks.is_empty() {
                marks.push(Span::styled("schoon", Style::default().fg(Color::DarkGray)));
            }
            let mut row = vec![
                Span::styled(
                    format!("{:<10}", shorten(&repo.name, 10)),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                Span::styled(
                    format!("{:<10}", shorten(&repo.branch, 10)),
                    Style::default().fg(Color::Cyan),
                ),
            ];
            row.extend(marks);
            lines.push(Line::from(row));
            lines.push(Line::from(Span::styled(
                format!("   {}", shorten(&repo.last, area.width.saturating_sub(5) as usize)),
                Style::default().fg(Color::DarkGray),
            )));
        }
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(" projecten ")),
            area,
        );
    }

    fn draw_status(&self, frame: &mut Frame, area: Rect) {
        let when = self
            .last_mail
            .map(|at| {
                let secs = at.elapsed().as_secs();
                if secs < 90 {
                    format!("{secs} s")
                } else {
                    format!("{} min", secs / 60)
                }
            })
            .unwrap_or_else(|| "…".into());
        let left = MAIL_EVERY
            .checked_sub(self.last_mail.map(|at| at.elapsed()).unwrap_or(MAIL_EVERY))
            .unwrap_or_default();
        let line = Line::from(vec![
            Span::styled(" q ", Style::default().add_modifier(Modifier::REVERSED)),
            Span::raw(" stop   "),
            Span::styled(" r ", Style::default().add_modifier(Modifier::REVERSED)),
            Span::raw(" ververs   "),
            Span::styled(" j/k ", Style::default().add_modifier(Modifier::REVERSED)),
            Span::raw(" taken   "),
            Span::styled(
                format!(
                    " post {when} geleden · volgende over {} min · {} ",
                    left.as_secs().div_ceil(60),
                    stamp().clock
                ),
                Style::default().fg(Color::DarkGray),
            ),
        ]);
        frame.render_widget(Paragraph::new(line), area);
    }
}

// ---------------------------------------------------------------------------
// The drums

struct Stamp {
    clock: String,
    date: String,
    week: String,
}

/// The clock without a date library: the system's own report, read once.
fn stamp() -> Stamp {
    let text = Command::new("date")
        .args(["+%H:%M|%a %d %b %Y|week %V"])
        .output()
        .ok()
        .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_string())
        .unwrap_or_default();
    let mut parts = text.split('|');
    Stamp {
        clock: parts.next().unwrap_or("--:--").to_string(),
        date: parts.next().unwrap_or("").to_string(),
        week: parts.next().unwrap_or("").to_string(),
    }
}

/// The post, asked of letterbox in one go: `--summary` is one IMAP session
/// for the counts and the newest five. A child that wedges is given ten
/// seconds and then reported, never waited on for ever.
fn fetch_mail() -> Mail {
    let lb = home().join(".local/bin/lb");
    let lb = if lb.is_file() { lb } else { PathBuf::from("lb") };
    let mut mail = Mail::default();
    // letterbox itself gives up on a silent server after thirty seconds; the
    // outer limit is there for a child that will not die, not to punish a slow
    // afternoon at Gmail.
    let out = Command::new("timeout")
        .args(["45"])
        .arg(&lb)
        .arg("--summary")
        .output()
        .or_else(|_| Command::new(&lb).arg("--summary").output());
    let out = match out {
        Ok(out) => out,
        Err(err) => {
            mail.problem = Some(format!("lb: {err}"));
            return mail;
        }
    };
    if !out.status.success() {
        let why = String::from_utf8_lossy(&out.stderr);
        let first = why.lines().next().unwrap_or("").trim().to_string();
        mail.problem = Some(match (out.status.code(), first.is_empty()) {
            (Some(124), _) => "lb deed er langer dan 45 s over".to_string(),
            (_, false) => first,
            (Some(code), true) => format!("lb stopte met code {code}"),
            (None, true) => "lb werd afgebroken".to_string(),
        });
        return mail;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    for line in text.lines() {
        let line = line.trim_end();
        if let Some(value) = line.strip_prefix("unread ") {
            mail.unread = value.trim().parse().ok();
        } else if let Some(value) = line.strip_prefix("fresh ") {
            mail.fresh = value.trim().parse().ok();
        } else if let Some(rest) = line.strip_prefix("mail ") {
            // The date is the first thing letterbox prints and the first thing
            // a glance does not need: the newest five are all recent, and the
            // room is better spent on the subject.
            mail.recent.push(shorten(without_date(rest), 200));
        }
    }
    if mail.unread.is_none() {
        mail.problem = Some("lb gaf geen telling".to_string());
    }
    mail
}

fn read_tasks(sources: &[TodoSource]) -> (Vec<Task>, Vec<Task>) {
    let mut tasks = Vec::new();
    let mut waiting = Vec::new();
    for source in sources {
        let Ok(text) = std::fs::read_to_string(&source.path) else {
            continue;
        };
        let mut inside = false;
        let mut in_waiting = false;
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix("## ") {
                in_waiting = rest.trim().eq_ignore_ascii_case("waiting on other people");
                if inside {
                    break;
                }
                inside = rest.trim().starts_with(&source.heading);
                continue;
            }
            if in_waiting && line.trim_start().starts_with("- ") {
                waiting.push(Task {
                    text: shorten(&strip_markdown(line.trim_start()[2..].trim()), 300),
                });
            }
            if !inside {
                continue;
            }
            let line = line.trim();
            if !line.starts_with("- ") {
                continue;
            }
            let text = strip_markdown(&line[2..]);
            // A queue keeps its history; a dashboard does not. What says
            // "merged" is done, whatever heading it still sits under.
            if text.to_ascii_lowercase().contains("merged") {
                continue;
            }
            tasks.push(Task {
                text: shorten(&text, 300),
            });
        }
    }
    (tasks, waiting)
}

/// Markdown read aloud: the emphasis and the code ticks off, the words kept.
fn strip_markdown(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut ticks = false;
    for ch in text.chars() {
        match ch {
            '*' | '`' | '_' => {
                if ch == '`' {
                    ticks = !ticks;
                }
            }
            _ => out.push(ch),
        }
    }
    let _ = ticks;
    out.trim().to_string()
}

fn look_at_repo(path: &Path) -> Repo {
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .unwrap_or_else(|| path.display().to_string());
    let git = |args: &[&str]| -> Option<String> {
        let out = Command::new("git")
            .arg("-C")
            .arg(path)
            .args(args)
            .output()
            .ok()?;
        out.status
            .success()
            .then(|| String::from_utf8_lossy(&out.stdout).trim().to_string())
    };
    let branch = git(&["rev-parse", "--abbrev-ref", "HEAD"]).unwrap_or_else(|| "?".into());
    let dirty = git(&["status", "--porcelain"])
        .map(|text| text.lines().count())
        .unwrap_or(0);
    let ahead = git(&["rev-list", "--count", "@{u}..HEAD"])
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let behind = git(&["rev-list", "--count", "HEAD..@{u}"])
        .and_then(|n| n.parse().ok())
        .unwrap_or(0);
    let last = git(&["log", "-1", "--format=%cr · %s"]).unwrap_or_else(|| "geen commits".into());
    Repo {
        name,
        branch,
        dirty,
        ahead,
        behind,
        last,
    }
}

/// The filesystems the operator cares about, as `df` reports them: a mount,
/// what it holds and how full it is.
fn read_disks() -> Vec<Disk> {
    let out = Command::new("df")
        .args(["-h", "--output=target,used,size,pcent", "/", "/home"])
        .output();
    let Ok(out) = out else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let mut disks: Vec<Disk> = Vec::new();
    for line in text.lines().skip(1) {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 4 {
            continue;
        }
        let percent = fields[3].trim_end_matches('%').parse::<u8>().unwrap_or(0);
        let mount = fields[0].to_string();
        // `/home` on the same filesystem as `/` is the same disk: say it once.
        if disks.iter().any(|disk| disk.used == fields[1] && disk.size == fields[2]) {
            continue;
        }
        disks.push(Disk {
            mount,
            used: fields[1].to_string(),
            size: fields[2].to_string(),
            percent,
        });
    }
    disks
}

fn read_system() -> System {
    let load = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .map(|text| {
            text.split_whitespace()
                .take(3)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_else(|| "—".into());

    let memory = std::fs::read_to_string("/proc/meminfo")
        .ok()
        .and_then(|text| {
            let mut total = None;
            let mut free = None;
            for line in text.lines() {
                if let Some(rest) = line.strip_prefix("MemTotal:") {
                    total = rest.split_whitespace().next().and_then(|n| n.parse::<u64>().ok());
                }
                if let Some(rest) = line.strip_prefix("MemAvailable:") {
                    free = rest.split_whitespace().next().and_then(|n| n.parse::<u64>().ok());
                }
            }
            let total = total?;
            let free = free?;
            Some(format!(
                "{:.1} / {:.1} GB",
                (total - free) as f64 / 1_048_576.0,
                total as f64 / 1_048_576.0
            ))
        })
        .unwrap_or_else(|| "—".into());

    let uptime = std::fs::read_to_string("/proc/uptime")
        .ok()
        .and_then(|text| text.split_whitespace().next()?.parse::<f64>().ok())
        .map(|secs| {
            let days = (secs / 86_400.0) as u64;
            let hours = ((secs % 86_400.0) / 3_600.0) as u64;
            if days > 0 {
                format!("{days}d {hours}u")
            } else {
                format!("{hours}u")
            }
        })
        .unwrap_or_else(|| "—".into());

    System {
        load,
        memory,
        uptime,
    }
}

/// `2026-11-27 08:46 from subject` without the date and time.
fn without_date(line: &str) -> &str {
    let mut parts = line.splitn(3, ' ');
    let day = parts.next().unwrap_or("");
    let clock = parts.next().unwrap_or("");
    let rest = parts.next().unwrap_or("");
    let looks_like_a_date = day.len() == 10
        && day.as_bytes().get(4) == Some(&b'-')
        && clock.len() == 5
        && clock.as_bytes().get(2) == Some(&b':');
    if looks_like_a_date { rest } else { line }
}

/// One line, never wider than asked.
fn shorten(text: &str, width: usize) -> String {
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if flat.chars().count() <= width {
        return flat;
    }
    let head: String = flat.chars().take(width.saturating_sub(1)).collect();
    format!("{head}…")
}
