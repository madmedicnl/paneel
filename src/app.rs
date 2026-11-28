//! The state behind the screen: what is selected, which mode is on, and what
//! a key does.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::{Duration, Instant};

use chrono::{Datelike, Local};
use crossterm::event::{KeyCode, KeyEvent, KeyModifiers, MouseEvent, MouseEventKind};

use crate::config::{self, Config};
use crate::data::{self, Agent, Cheap, Disk, Mail, Repo, System};
use crate::notes::{self, Task, Tree};
use crate::theme::{self, Theme};
use crate::util;

pub const TICK: Duration = Duration::from_millis(500);
pub const MAIL_EVERY: Duration = Duration::from_secs(300);
pub const CHEAP_EVERY: Duration = Duration::from_secs(5);

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dashboard,
    Notes,
    Kanban,
}

impl Mode {
    pub fn title(self) -> &'static str {
        match self {
            Mode::Dashboard => "dashboard",
            Mode::Notes => "notities",
            Mode::Kanban => "kanban",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Focus {
    Notes,
    Tasks,
    Preview,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InputKind {
    NewNote,
    NewCard,
    Search,
}

pub struct Input {
    pub kind: InputKind,
    pub buffer: String,
}

enum Pending {
    Note {
        path: PathBuf,
        is_dir: bool,
    },
    Card {
        path: PathBuf,
        line: usize,
        text: String,
    },
}

pub enum Action {
    None,
    OpenMail,
    Edit(PathBuf),
}

pub struct App {
    pub cfg: Config,
    pub theme: Theme,
    pub mode: Mode,
    pub focus: Focus,
    pub data: Cheap,
    pub mail: Mail,
    pub tree: Tree,
    pub collapsed: HashSet<PathBuf>,
    pub note_sel: usize,
    pub task_sel: usize,
    pub preview_scroll: usize,
    pub agent_scroll: usize,
    pub kanban_col: usize,
    pub kanban_row: usize,
    pub hide_done: bool,
    pub hide_done_kanban: bool,
    pub search: String,
    pub input: Option<Input>,
    pub help: bool,
    pub settings: Option<usize>,
    pending: Option<Pending>,
    pub help_scroll: usize,
    pub status: String,
    pub quit: bool,
    pub mail_age: Option<Duration>,
    pub clock: String,
    pub utc_clock: String,
    pub date: String,
    pub week: String,

    mail_rx: Receiver<Mail>,
    mail_tx: Sender<Mail>,
    mail_busy: bool,
    last_mail: Option<Instant>,
    last_cheap: Instant,
    action: Action,
    offline: bool,
}

impl App {
    pub fn new(cfg: Config) -> Self {
        Self::build(cfg, false)
    }

    /// No network: used by `--snapshot`, so a test never waits on IMAP.
    pub fn offline(cfg: Config) -> Self {
        Self::build(cfg, true)
    }

    /// A made-up screen for the README and for screenshots: no real mail, no
    /// private queue, nothing that belongs to the operator's machine.
    pub fn demo(cfg: Config) -> Self {
        let mut app = Self::build(cfg, true);
        app.mode = Mode::Dashboard;
        app.hide_done_kanban = false;
        app.mail = Mail {
            unread: Some(2),
            fresh: Some(7),
            recent: vec![
                data::mail::Row {
                    when: "15:43".into(),
                    from: "nieuwsbrief@…".into(),
                    subject: "Black Friday Weekend".into(),
                },
                data::mail::Row {
                    when: "14:11".into(),
                    from: "info@…".into(),
                    subject: "Speciaal voor jou geselecteerd".into(),
                },
                data::mail::Row {
                    when: "14:03".into(),
                    from: "help@…".into(),
                    subject: "Santa's been a bad influence".into(),
                },
                data::mail::Row {
                    when: "13:20".into(),
                    from: "no-reply@…".into(),
                    subject: "Jouw favoriete item is afgeprijsd".into(),
                },
                data::mail::Row {
                    when: "11:07".into(),
                    from: "no-reply@…".into(),
                    subject: "Je bon voor je bestelling".into(),
                },
            ],
            problem: None,
        };
        app.mail_age = Some(Duration::from_secs(120));
        app.data = Cheap {
            repos: vec![
                Repo {
                    name: "sdrcrow".into(),
                    branch: "main".into(),
                    dirty: 2,
                    ahead: 3,
                    behind: 0,
                    last: "2026-11-28 · The marker moves past #748".into(),
                },
                Repo {
                    name: "letterbox".into(),
                    branch: "master".into(),
                    dirty: 0,
                    ahead: 0,
                    behind: 0,
                    last: "2026-11-27 · --summary, one session".into(),
                },
            ],
            agents: vec![
                Agent {
                    name: "opencode".into(),
                    dir: "~/sdrcrow".into(),
                    elapsed: "2u 14m".into(),
                    secs: 8_040,
                },
                Agent {
                    name: "claude".into(),
                    dir: "~/peepin".into(),
                    elapsed: "38 min".into(),
                    secs: 2_280,
                },
            ],
            disks: vec![
                Disk {
                    mount: "/".into(),
                    used: "818G".into(),
                    size: "1,9T".into(),
                    percent: 45,
                },
                Disk {
                    mount: "/boot".into(),
                    used: "438M".into(),
                    size: "2,0G".into(),
                    percent: 22,
                },
                Disk {
                    mount: "/mnt/Reserve".into(),
                    used: "380G".into(),
                    size: "682G".into(),
                    percent: 56,
                },
            ],
            system: System {
                load: "0.63 0.73 0.66".into(),
                memory: "5.5 / 62.6 GB".into(),
                uptime: "3d 4u".into(),
            },
        };
        app
    }

    fn build(cfg: Config, offline: bool) -> Self {
        let (mail_tx, mail_rx) = channel();
        let theme = theme::by_name(&cfg.theme);
        let data = data::cheap(&cfg);
        let tree = notes::scan(&cfg.notes, &HashSet::new(), "");
        let hide_done = cfg.hide_done;
        let hide_done_kanban = cfg.hide_done_kanban;
        let note_sel = tree
            .entries
            .iter()
            .position(|entry| !entry.is_dir)
            .unwrap_or(0);
        let mut app = Self {
            cfg,
            theme,
            mode: Mode::Dashboard,
            focus: Focus::Notes,
            data,
            mail: Mail::default(),
            tree,
            collapsed: HashSet::new(),
            note_sel,
            task_sel: 0,
            preview_scroll: 0,
            agent_scroll: 0,
            kanban_col: 0,
            kanban_row: 0,
            hide_done,
            hide_done_kanban,
            search: String::new(),
            input: None,
            help: false,
            settings: None,
            pending: None,
            help_scroll: 0,
            status: String::new(),
            quit: false,
            mail_age: None,
            clock: String::new(),
            utc_clock: String::new(),
            date: String::new(),
            week: String::new(),
            mail_rx,
            mail_tx,
            mail_busy: false,
            last_mail: None,
            last_cheap: Instant::now(),
            action: Action::None,
            offline,
        };
        app.clock_now();
        app.refresh(false);
        app
    }

    // ---------------------------------------------------------------------
    // Time

    pub fn clock_now(&mut self) {
        let now = Local::now();
        self.clock = now.format("%H:%M").to_string();
        self.utc_clock = chrono::Utc::now().format("%H:%M").to_string();
        let days = ["ma", "di", "wo", "do", "vr", "za", "zo"];
        let months = [
            "jan", "feb", "mrt", "apr", "mei", "jun", "jul", "aug", "sep", "okt", "nov", "dec",
        ];
        let day = days[now.weekday().num_days_from_monday() as usize];
        let month = months[now.month0() as usize];
        self.date = format!("{day} {} {} {}", now.day(), month, now.year());
        self.week = format!("week {}", now.iso_week().week());
    }

    // ---------------------------------------------------------------------
    // Refreshing

    pub fn refresh(&mut self, force_mail: bool) {
        self.data = data::cheap(&self.cfg);
        self.refresh_notes();
        self.last_cheap = Instant::now();

        let wait = if self.mail.problem.is_some() {
            Duration::from_secs(60)
        } else {
            MAIL_EVERY
        };
        let due = self.last_mail.map(|at| at.elapsed() > wait).unwrap_or(true);
        if self.cfg.mail && !self.offline && (due || force_mail) && !self.mail_busy {
            self.ask_for_mail();
        }
    }

    /// Only the notes moved: re-read them and keep the selection, without
    /// asking git, df or the mail server again.
    pub fn refresh_notes(&mut self) {
        let selected_path = self.selected_entry().map(|entry| entry.path.clone());
        let scroll = self.preview_scroll;
        self.tree = notes::scan(&self.cfg.notes, &self.collapsed, &self.search);
        if let Some(path) = selected_path {
            if let Some(index) = self
                .tree
                .entries
                .iter()
                .position(|entry| entry.path == path)
            {
                self.note_sel = index;
            }
        }
        self.clamp(Some(scroll));
    }

    fn ask_for_mail(&mut self) {
        self.mail_busy = true;
        let tx = self.mail_tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(data::mail::fetch());
        });
    }

    /// Read the mail thread and the cheap clocks. Called every tick.
    pub fn tick(&mut self) {
        self.clock_now();
        while let Ok(mail) = self.mail_rx.try_recv() {
            if mail.unread.is_none() && mail.recent.is_empty() {
                self.mail.problem = mail.problem;
            } else {
                self.mail = mail;
            }
            self.mail_busy = false;
            self.mail_age = Some(Duration::ZERO);
            self.last_mail = Some(Instant::now());
        }
        if let Some(at) = self.last_mail {
            self.mail_age = Some(at.elapsed());
        }
        if self.last_cheap.elapsed() > CHEAP_EVERY {
            self.refresh(false);
        }
    }

    fn clamp(&mut self, keep_scroll: Option<usize>) {
        if self.tree.entries.is_empty() {
            self.note_sel = 0;
        } else {
            self.note_sel = self.note_sel.min(self.tree.entries.len() - 1);
        }
        let tasks = self.tasks_visible().len();
        if tasks == 0 {
            self.task_sel = 0;
        } else {
            self.task_sel = self.task_sel.min(tasks - 1);
        }
        if self.data.agents.is_empty() {
            self.agent_scroll = 0;
        } else {
            self.agent_scroll = self.agent_scroll.min(self.data.agents.len() - 1);
        }
        self.clamp_kanban();
        self.preview_scroll = keep_scroll.unwrap_or(self.preview_scroll);
    }

    fn clamp_kanban(&mut self) {
        if self.cfg.columns.is_empty() {
            self.kanban_col = 0;
            return;
        }
        self.kanban_col = self.kanban_col.min(self.cfg.columns.len() - 1);
        let cards = self.kanban_cards(self.kanban_col).len();
        if cards == 0 {
            self.kanban_row = 0;
        } else {
            self.kanban_row = self.kanban_row.min(cards - 1);
        }
    }

    // ---------------------------------------------------------------------
    // What is selected

    pub fn selected_entry(&self) -> Option<&notes::Entry> {
        self.tree.entries.get(self.note_sel)
    }

    pub fn selected_note(&self) -> Option<&Path> {
        let entry = self.selected_entry()?;
        if entry.is_dir {
            None
        } else {
            Some(entry.path.as_path())
        }
    }

    pub fn tasks_visible(&self) -> Vec<&Task> {
        self.tree
            .tasks
            .iter()
            .filter(|task| !self.hide_done || !task.done)
            .collect()
    }

    pub fn selected_task(&self) -> Option<&Task> {
        self.tasks_visible().get(self.task_sel).copied()
    }

    pub fn kanban_cards(&self, column: usize) -> Vec<&Task> {
        let Some(wanted) = self.cfg.columns.get(column) else {
            return Vec::new();
        };
        self.tree
            .tasks
            .iter()
            .filter(|task| {
                if self.hide_done_kanban && task.done {
                    return false;
                }
                match &task.column {
                    Some(column_id) => {
                        let known = self
                            .cfg
                            .columns
                            .iter()
                            .any(|column| &column.id == column_id);
                        if known {
                            column_id == &wanted.id
                        } else {
                            column == 0
                        }
                    }
                    // A finished task without a column has earned the last
                    // one; an open one starts in the first.
                    None => {
                        if task.done {
                            column + 1 == self.cfg.columns.len()
                        } else {
                            column == 0
                        }
                    }
                }
            })
            .collect()
    }

    pub fn selected_card(&self) -> Option<&Task> {
        self.kanban_cards(self.kanban_col)
            .get(self.kanban_row)
            .copied()
    }

    pub fn preview_lines(&self) -> Vec<ratatui::text::Line<'static>> {
        match self.selected_note() {
            Some(path) => crate::markdown::render(&notes::read_note(path), &self.theme),
            None => vec![ratatui::text::Line::from(ratatui::text::Span::styled(
                "kies een notitie",
                self.theme.faint(),
            ))],
        }
    }

    // ---------------------------------------------------------------------
    // Keys

    pub fn on_key(&mut self, key: KeyEvent) {
        if key.kind != crossterm::event::KeyEventKind::Press {
            return;
        }
        if self.help {
            match key.code {
                KeyCode::Esc | KeyCode::Char('?') => self.help = false,
                KeyCode::Char('q') => self.quit = true,
                KeyCode::Down | KeyCode::Char('j') => self.help_scroll += 1,
                KeyCode::Up | KeyCode::Char('k') => {
                    self.help_scroll = self.help_scroll.saturating_sub(1)
                }
                KeyCode::PageDown => self.help_scroll += 10,
                KeyCode::PageUp => self.help_scroll = self.help_scroll.saturating_sub(10),
                KeyCode::Char('g') => self.help_scroll = 0,
                KeyCode::Char('G') => self.help_scroll = 1000,
                _ => {}
            }
            return;
        }
        if self.input.is_some() {
            self.on_input_key(key.code);
            return;
        }
        if self.settings.is_some() {
            self.settings_key(key.code);
            return;
        }
        if self.pending.is_some() {
            self.pending_key(key.code);
            return;
        }
        match key.code {
            KeyCode::Char('q') => {
                self.quit = true;
                return;
            }
            KeyCode::Char('?') => {
                self.help = true;
                self.help_scroll = 0;
                return;
            }
            KeyCode::Char('r') => {
                self.status = "alles verversd".to_string();
                self.refresh(true);
                return;
            }
            KeyCode::Char(',') => {
                self.settings = Some(
                    theme::THEMES
                        .iter()
                        .position(|(id, _)| *id == self.theme.name)
                        .unwrap_or(0),
                );
                return;
            }
            KeyCode::Char('D') | KeyCode::Char('1') => {
                self.mode = Mode::Dashboard;
                return;
            }
            KeyCode::Char('N') | KeyCode::Char('2') => {
                self.mode = Mode::Notes;
                return;
            }
            KeyCode::Char('W') | KeyCode::Char('3') => {
                self.mode = Mode::Kanban;
                return;
            }
            KeyCode::Esc => {
                self.help = true;
                self.help_scroll = 0;
                return;
            }
            _ => {}
        }
        match self.mode {
            Mode::Dashboard => self.dashboard_key(key),
            Mode::Notes => self.notes_key(key),
            Mode::Kanban => self.kanban_key(key),
        }
    }

    fn pending_key(&mut self, code: KeyCode) {
        match code {
            KeyCode::Enter | KeyCode::Char('y') | KeyCode::Char('Y') => self.confirm_pending(),
            KeyCode::Esc | KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Char('q') => {
                self.pending = None;
                self.status = "niets verwijderd".to_string();
            }
            _ => {}
        }
    }

    pub fn pending_question(&self) -> Option<String> {
        match &self.pending {
            Some(Pending::Note { path, is_dir }) => {
                let name = path
                    .file_name()
                    .map(|name| name.to_string_lossy().to_string())
                    .unwrap_or_default();
                Some(format!(
                    "{} verwijderen: {}",
                    if *is_dir { "map" } else { "notitie" },
                    name
                ))
            }
            Some(Pending::Card { text, .. }) => {
                Some(format!("kaart verwijderen: {}", util::shorten(text, 34)))
            }
            None => None,
        }
    }

    fn request_delete(&mut self) {
        if self.mode == Mode::Kanban {
            if let Some(task) = self.selected_card().cloned() {
                self.pending = Some(Pending::Card {
                    path: task.path,
                    line: task.line,
                    text: task.text,
                });
            }
            return;
        }
        if self.mode != Mode::Notes {
            return;
        }
        if self.focus == Focus::Tasks {
            if let Some(task) = self.selected_task().cloned() {
                self.pending = Some(Pending::Card {
                    path: task.path,
                    line: task.line,
                    text: task.text,
                });
            }
            return;
        }
        if let Some(entry) = self.selected_entry() {
            self.pending = Some(Pending::Note {
                path: entry.path.clone(),
                is_dir: entry.is_dir,
            });
        }
    }

    fn confirm_pending(&mut self) {
        let Some(pending) = self.pending.take() else {
            return;
        };
        match pending {
            Pending::Note { path, .. } => match notes::trash(&self.cfg.notes, &path) {
                Ok(_) => {
                    self.status = "naar .paneel-trash".to_string();
                    self.refresh_notes();
                }
                Err(err) => self.status = format!("kon niet verwijderen: {err}"),
            },
            Pending::Card { path, line, .. } => match notes::delete_task(&path, line) {
                Ok(()) => {
                    self.status = "verwijderd".to_string();
                    self.refresh_notes();
                }
                Err(err) => self.status = format!("kon de kaart niet verwijderen: {err}"),
            },
        }
    }

    fn settings_key(&mut self, code: KeyCode) {
        let selected = self.settings.unwrap_or(0);
        match code {
            KeyCode::Esc | KeyCode::Char('q') | KeyCode::Char(',') => self.settings = None,
            KeyCode::Down | KeyCode::Char('j') => {
                let last = theme::THEMES.len().saturating_sub(1);
                self.settings = Some((selected + 1).min(last));
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.settings = Some(selected.saturating_sub(1));
            }
            KeyCode::Enter => {
                if let Some((id, _)) = theme::THEMES.get(selected) {
                    self.theme = theme::by_name(id);
                    self.cfg.theme = id.to_string();
                    let _ = config::save_theme(id);
                    self.status = format!("thema: {id}");
                }
                self.settings = None;
            }
            _ => {}
        }
    }

    pub fn on_mouse(&mut self, mouse: MouseEvent) {
        match mouse.kind {
            MouseEventKind::ScrollDown => self.scroll_by(1),
            MouseEventKind::ScrollUp => self.scroll_by(-1),
            _ => {}
        }
    }

    fn scroll_by(&mut self, direction: i64) {
        match self.mode {
            Mode::Dashboard => {
                let last = self.data.agents.len().saturating_sub(1);
                let next = self.agent_scroll as i64 + direction;
                self.agent_scroll = next.clamp(0, last as i64) as usize;
            }
            Mode::Notes => self.move_notes(direction),
            Mode::Kanban => {
                let last = self.kanban_cards(self.kanban_col).len().saturating_sub(1);
                let next = self.kanban_row as i64 + direction;
                self.kanban_row = next.clamp(0, last as i64) as usize;
            }
        }
    }

    fn dashboard_key(&mut self, key: KeyEvent) {
        let step = 1usize;
        match key.code {
            KeyCode::Down | KeyCode::Char('j') => {
                self.agent_scroll =
                    (self.agent_scroll + step).min(self.data.agents.len().saturating_sub(1))
            }
            KeyCode::Up | KeyCode::Char('k') => {
                self.agent_scroll = self.agent_scroll.saturating_sub(step)
            }
            KeyCode::Char('g') => self.agent_scroll = 0,
            KeyCode::Char('G') => self.agent_scroll = self.data.agents.len().saturating_sub(1),
            KeyCode::Enter | KeyCode::Char('e') if self.cfg.mail => {
                self.action = Action::OpenMail;
            }
            _ => {}
        }
    }

    fn notes_key(&mut self, key: KeyEvent) {
        match key.code {
            KeyCode::Tab => {
                self.focus = match self.focus {
                    Focus::Notes => Focus::Tasks,
                    Focus::Tasks => Focus::Preview,
                    Focus::Preview => Focus::Notes,
                }
            }
            KeyCode::BackTab => {
                self.focus = match self.focus {
                    Focus::Notes => Focus::Preview,
                    Focus::Tasks => Focus::Notes,
                    Focus::Preview => Focus::Tasks,
                }
            }
            KeyCode::Down | KeyCode::Char('j') => self.move_notes(1),
            KeyCode::Up | KeyCode::Char('k') => self.move_notes(-1),
            KeyCode::PageDown => self.preview_scroll = self.preview_scroll.saturating_add(10),
            KeyCode::PageUp => self.preview_scroll = self.preview_scroll.saturating_sub(10),
            KeyCode::Home => self.preview_scroll = 0,
            KeyCode::Enter => self.open_selected(),
            KeyCode::Char(' ') => self.activate_space(),
            KeyCode::Char('e') => self.edit_selected(),
            KeyCode::Char('d') => self.request_delete(),
            KeyCode::Char('c') => {
                self.input = Some(Input {
                    kind: InputKind::NewNote,
                    buffer: String::new(),
                })
            }
            KeyCode::Char('T') => self.daily_note(),
            KeyCode::Char('/') => {
                self.input = Some(Input {
                    kind: InputKind::Search,
                    buffer: self.search.clone(),
                })
            }
            KeyCode::Char('H') => {
                self.hide_done = !self.hide_done;
                self.status = if self.hide_done {
                    "klare taken verborgen".to_string()
                } else {
                    "klare taken zichtbaar".to_string()
                };
                self.clamp(None);
            }
            _ => {}
        }
    }

    fn move_notes(&mut self, direction: i64) {
        match self.focus {
            Focus::Notes => {
                if self.tree.entries.is_empty() {
                    return;
                }
                let last = self.tree.entries.len() - 1;
                let next = self.note_sel as i64 + direction;
                self.note_sel = next.clamp(0, last as i64) as usize;
                self.preview_scroll = 0;
            }
            Focus::Tasks => {
                let last = self.tasks_visible().len().saturating_sub(1);
                let next = self.task_sel as i64 + direction;
                self.task_sel = next.clamp(0, last as i64) as usize;
            }
            Focus::Preview => {
                if direction > 0 {
                    self.preview_scroll = self.preview_scroll.saturating_add(1);
                } else {
                    self.preview_scroll = self.preview_scroll.saturating_sub(1);
                }
            }
        }
    }

    fn open_selected(&mut self) {
        match self.focus {
            Focus::Notes => {
                if let Some(entry) = self.selected_entry() {
                    if entry.is_dir {
                        let path = entry.path.clone();
                        if !self.collapsed.remove(&path) {
                            self.collapsed.insert(path);
                        }
                        self.refresh_notes();
                    } else {
                        self.focus = Focus::Preview;
                        self.preview_scroll = 0;
                    }
                }
            }
            Focus::Tasks => {
                if let Some(task) = self.selected_task().cloned() {
                    self.select_path(&task.path);
                    self.focus = Focus::Preview;
                    self.preview_scroll = 0;
                }
            }
            Focus::Preview => {}
        }
    }

    fn activate_space(&mut self) {
        if self.focus != Focus::Tasks {
            return;
        }
        let Some(task) = self.selected_task().cloned() else {
            return;
        };
        let done = !task.done;
        match notes::toggle(&task.path, task.line, done) {
            Ok(()) => {
                self.status = if done {
                    "taak afgevinkt".to_string()
                } else {
                    "taak weer open".to_string()
                };
                self.refresh_notes();
            }
            Err(err) => self.status = format!("kon de taak niet bijwerken: {err}"),
        }
    }

    fn edit_selected(&mut self) {
        let path = match self.mode {
            Mode::Kanban => self.selected_card().map(|task| task.path.clone()),
            _ => match self.focus {
                Focus::Tasks => self.selected_task().map(|task| task.path.clone()),
                _ => self.selected_note().map(Path::to_path_buf),
            },
        };
        if let Some(path) = path {
            self.action = Action::Edit(path);
        }
    }

    fn daily_note(&mut self) {
        match notes::daily(&self.cfg.notes) {
            Ok(path) => {
                self.refresh_notes();
                self.select_path(&path);
                self.mode = Mode::Notes;
                self.focus = Focus::Preview;
                self.preview_scroll = 0;
                self.status = "dagelijkse notitie".to_string();
            }
            Err(err) => self.status = format!("kon de dagelijkse notitie niet maken: {err}"),
        }
    }

    fn select_path(&mut self, path: &Path) {
        if let Some(index) = self
            .tree
            .entries
            .iter()
            .position(|entry| entry.path == path)
        {
            self.note_sel = index;
        }
    }

    fn kanban_key(&mut self, key: KeyEvent) {
        let step = 1i64;
        let shift = key.modifiers.contains(KeyModifiers::SHIFT);
        match key.code {
            KeyCode::Left if shift => self.move_card(-step),
            KeyCode::Right if shift => self.move_card(step),
            KeyCode::Left | KeyCode::Char('h') => {
                self.kanban_col = self.kanban_col.saturating_sub(1);
                self.kanban_row = 0;
            }
            KeyCode::Right | KeyCode::Char('l') => {
                if !self.cfg.columns.is_empty() {
                    self.kanban_col = (self.kanban_col + 1).min(self.cfg.columns.len() - 1);
                }
                self.kanban_row = 0;
            }
            KeyCode::Down | KeyCode::Char('j') => {
                let last = self.kanban_cards(self.kanban_col).len().saturating_sub(1);
                self.kanban_row = (self.kanban_row + 1).min(last);
            }
            KeyCode::Up | KeyCode::Char('k') => self.kanban_row = self.kanban_row.saturating_sub(1),
            KeyCode::Char('H') => self.move_card(-step),
            KeyCode::Char('L') => self.move_card(step),
            KeyCode::Enter | KeyCode::Char('e') => self.edit_selected(),
            KeyCode::Char('d') => self.request_delete(),
            KeyCode::Char(' ') => {
                if let Some(task) = self.selected_card().cloned() {
                    let done = !task.done;
                    let _ = notes::toggle(&task.path, task.line, done);
                    self.refresh_notes();
                }
            }
            KeyCode::Char('a') => {
                self.input = Some(Input {
                    kind: InputKind::NewCard,
                    buffer: String::new(),
                });
            }
            KeyCode::Char('o') => {
                self.hide_done_kanban = !self.hide_done_kanban;
                self.status = if self.hide_done_kanban {
                    "klare kaarten verborgen".to_string()
                } else {
                    "klare kaarten zichtbaar".to_string()
                };
                self.clamp(None);
            }
            _ => {}
        }
        self.clamp_kanban();
    }

    fn move_card(&mut self, direction: i64) {
        let Some(task) = self.selected_card().cloned() else {
            return;
        };
        let target = self.kanban_col as i64 + direction;
        if target < 0 || target as usize >= self.cfg.columns.len() {
            return;
        }
        let target = target as usize;
        let column = self.cfg.columns[target].id.clone();
        match notes::set_column(&task.path, task.line, &column) {
            Ok(()) => {
                self.kanban_col = target;
                self.kanban_row = 0;
                self.refresh_notes();
                self.status = format!("kaart naar {}", self.cfg.column_title(&column));
            }
            Err(err) => self.status = format!("kon de kaart niet verplaatsen: {err}"),
        }
    }

    fn on_input_key(&mut self, code: KeyCode) {
        let Some(input) = self.input.as_mut() else {
            return;
        };
        match code {
            KeyCode::Esc => {
                let search = input.kind == InputKind::Search;
                self.input = None;
                if search {
                    self.search.clear();
                    self.refresh_notes();
                }
            }
            KeyCode::Enter => {
                let kind = input.kind;
                let value = input.buffer.clone();
                self.input = None;
                match kind {
                    InputKind::NewNote => self.create_note(&value),
                    InputKind::NewCard => self.create_card(&value),
                    InputKind::Search => {
                        self.search = value;
                        self.note_sel = 0;
                        self.refresh_notes();
                        self.status = if self.search.is_empty() {
                            "zoekopdracht gewist".to_string()
                        } else {
                            format!("gezocht op “{}”", self.search)
                        };
                    }
                }
            }
            KeyCode::Backspace => {
                input.buffer.pop();
            }
            KeyCode::Char(ch) if input.buffer.chars().count() < 120 => {
                input.buffer.push(ch);
            }
            _ => {}
        }
    }

    fn create_note(&mut self, title: &str) {
        match notes::create_note(&self.cfg.notes, title) {
            Ok(path) => {
                self.search.clear();
                self.refresh_notes();
                self.select_path(&path);
                self.mode = Mode::Notes;
                self.focus = Focus::Preview;
                self.preview_scroll = 0;
                self.status = format!(
                    "nieuwe notitie: {}",
                    path.file_name().unwrap_or_default().to_string_lossy()
                );
            }
            Err(err) => self.status = format!("kon de notitie niet maken: {err}"),
        }
    }

    fn create_card(&mut self, text: &str) {
        let Some(column) = self.cfg.columns.get(self.kanban_col).cloned() else {
            return;
        };
        let wanted = text.split_whitespace().collect::<Vec<_>>().join(" ");
        match notes::create_card(&self.cfg.kanban_path(), &wanted, &column.id) {
            Ok(()) => {
                self.refresh_notes();
                let row = self
                    .kanban_cards(self.kanban_col)
                    .iter()
                    .position(|task| task.text == wanted);
                if let Some(row) = row {
                    self.kanban_row = row;
                }
                self.status = format!("kaart toegevoegd aan {}", column.title);
            }
            Err(err) => self.status = format!("kon de kaart niet maken: {err}"),
        }
    }

    pub fn take_action(&mut self) -> Action {
        std::mem::replace(&mut self.action, Action::None)
    }

    pub fn mail_age_text(&self) -> String {
        match self.mail_age {
            Some(age) => format!("post {}", util::human_age(age.as_secs())),
            None => "post —".to_string(),
        }
    }
}
