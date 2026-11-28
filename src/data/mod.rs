//! The cheap half of the screen: everything that is local and can be read in
//! a few milliseconds. The mail is the one slow panel and lives in its own
//! module on its own clock.

pub mod agents;
pub mod mail;
pub mod repos;
pub mod system;

use crate::config::Config;

pub use agents::Agent;
pub use mail::Mail;
pub use repos::Repo;
pub use system::{Disk, System};

/// One pass over the local sources.
pub struct Cheap {
    pub repos: Vec<Repo>,
    pub agents: Vec<Agent>,
    pub disks: Vec<Disk>,
    pub system: System,
}

pub fn cheap(cfg: &Config) -> Cheap {
    Cheap {
        repos: cfg.repos.iter().map(|path| repos::look(path)).collect(),
        agents: agents::read(),
        disks: system::disks(),
        system: system::read(),
    }
}
