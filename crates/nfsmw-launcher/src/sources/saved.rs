//! The first saved source is active. An empty list means the player removed the last one.
use super::Repo;
use crate::config;
use std::path::Path;
use toml::{Table, Value};

pub const DEFAULT_SOURCE: &str = "https://github.com/meneerprins/nfs-mw-mods";
const ACTIVE: &str = "mods_repository";
const LIST: &str = "mods_repositories";

#[derive(Default, Debug, Clone)]
pub struct Saved {
    pub links: Vec<String>,
}

impl Repo {
    pub fn link(&self) -> String {
        format!("https://github.com/{}", self.slug)
    }
}

impl Saved {
    /// Older launchers only stored the last working link. Seed the default once,
    /// keeping that link active even when the default isn't available.
    pub fn read(table: &Table) -> Self {
        let mut saved = Self::default();
        let mut add = |link: &str| {
            if let Ok(repo) = Repo::parse(link) {
                let link = repo.link();
                if !saved.links.contains(&link) {
                    saved.links.push(link);
                }
            }
        };
        if let Some(active) = config::text(table, ACTIVE) {
            add(active);
        }
        match table.get(LIST).and_then(Value::as_array) {
            Some(links) => links.iter().filter_map(Value::as_str).for_each(add),
            None => add(DEFAULT_SOURCE),
        }
        saved
    }

    pub fn default_repo(&self) -> Option<Repo> {
        let repo = Repo::parse(DEFAULT_SOURCE).ok()?;
        self.links.contains(&repo.link()).then_some(repo)
    }

    pub fn active(&self) -> String {
        self.links.first().cloned().unwrap_or_default()
    }

    pub fn choose(&mut self, repo: &Repo) {
        let link = repo.link();
        self.links.retain(|url| url != &link);
        self.links.insert(0, link);
    }

    pub fn remove(&mut self, repo: &Repo) {
        let link = repo.link();
        self.links.retain(|url| url != &link);
    }

    pub fn save(&self, path: &Path) -> anyhow::Result<()> {
        config::edit(path, |table| {
            table.insert(LIST.into(), Value::Array(self.links.iter().cloned().map(Value::String).collect()));
            match self.links.first() {
                Some(active) => table.insert(ACTIVE.into(), Value::String(active.clone())),
                None => table.remove(ACTIVE),
            };
        })
    }

    pub fn needs_migration(table: &Table) -> bool {
        !table.contains_key(LIST)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fresh_source_can_be_removed_and_added_back_without_duplicates() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher.toml");
        let mut saved = Saved::read(&config::read(&path).unwrap());
        assert_eq!(saved.links, [DEFAULT_SOURCE]);
        let repo = Repo::parse(&format!("{}.GIT/", DEFAULT_SOURCE.to_uppercase())).unwrap();
        saved.remove(&repo);
        saved.save(&path).unwrap();
        let table = config::read(&path).unwrap();
        assert!(!Saved::needs_migration(&table));
        assert!(!table.contains_key(ACTIVE));
        let mut reopened = Saved::read(&table);
        assert!(reopened.links.is_empty());
        reopened.choose(&repo);
        reopened.choose(&Repo::parse(DEFAULT_SOURCE).unwrap());
        reopened.save(&path).unwrap();
        assert_eq!(Saved::read(&config::read(&path).unwrap()).links, [DEFAULT_SOURCE]);
    }

    #[test]
    fn existing_source_stays_active_and_removal_keeps_others() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("launcher.toml");
        let other = "https://github.com/team/mods";
        std::fs::write(&path, format!("{ACTIVE}='{other}.git/'\ncheck_updates=false")).unwrap();
        let table = config::read(&path).unwrap();
        assert!(Saved::needs_migration(&table));
        let mut saved = Saved::read(&table);
        assert_eq!(saved.links, [other, DEFAULT_SOURCE]);
        saved.save(&path).unwrap();
        saved = Saved::read(&config::read(&path).unwrap());
        assert_eq!(saved.links, [other, DEFAULT_SOURCE]);
        let default = Repo::parse(DEFAULT_SOURCE).unwrap();
        saved.choose(&default);
        assert_eq!(saved.links, [DEFAULT_SOURCE, other]);
        saved.remove(&default);
        saved.save(&path).unwrap();
        let table = config::read(&path).unwrap();
        assert_eq!(Saved::read(&table).links, [other]);
        assert_eq!(config::text(&table, ACTIVE), Some(other));
        assert_eq!(table["check_updates"].as_bool(), Some(false));
    }

    #[test]
    fn manual_default_before_migration_counts_once() {
        let mut table = Table::new();
        table.insert(ACTIVE.into(), Value::String(format!("{}.git/", DEFAULT_SOURCE.to_uppercase())));
        assert_eq!(Saved::read(&table).links, [DEFAULT_SOURCE]);
    }
}
