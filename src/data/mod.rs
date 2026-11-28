//! The cheap half of the screen: everything that is local and can be read in
//! a few milliseconds. The mail is the one slow panel and lives in its own
//! module on its own clock.

pub mod mail;
pub mod queue;
pub mod repos;
pub mod system;

use crate::config::Config;

pub use mail::Mail;
pub use queue::Task;
pub use repos::Repo;
pub use system::{Disk, System};

/// One pass over the local sources.
pub struct Cheap {
    pub repos: Vec<Repo>,
    pub todos: Vec<Task>,
    pub waiting: Vec<Task>,
    pub disks: Vec<Disk>,
    pub system: System,
    pub todo_names: String,
}

pub fn cheap(cfg: &Config) -> Cheap {
    let (todos, waiting) = queue::read(&cfg.todos);
    Cheap {
        repos: cfg.repos.iter().map(|path| repos::look(path)).collect(),
        todos,
        waiting,
        disks: system::disks(),
        system: system::read(),
        todo_names: cfg
            .todos
            .iter()
            .map(|source| source.name.clone())
            .collect::<Vec<_>>()
            .join(" · "),
    }
}
