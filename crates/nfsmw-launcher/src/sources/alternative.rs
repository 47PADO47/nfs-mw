//! A publisher may give a public copy a different ID. Keep the original in place.
//! Only a declared conflict and matching titles can offer the switch to a new ID.
use super::Entry;
use crate::library::{Item, Library};
use anyhow::{Context, Result, ensure};
use blackbox_modding::host::{MANIFEST_FILE, parse};
use nfsmw_config::modding::manager::switched;
use nfsmw_config::settings::mods::{ALLOWLIST_KEY, ModsMode, write_list};
use std::path::{Path, PathBuf};

impl Entry {
    pub fn alternative<'a>(&self, library: &'a Library) -> Option<&'a Item> {
        let mut matches = library.items.iter().filter(|item| {
            let row = &item.row;
            self.id != row.id
                && row.title.eq_ignore_ascii_case(&self.name)
                && self.conflicts_with(&row.id, &row.version)
        });
        let first = matches.next()?;
        matches.next().is_none().then_some(first)
    }
}

#[derive(Clone, Debug)]
pub struct Alternative {
    pub config: PathBuf,
    dir: PathBuf,
    id: String,
    version: String,
    source: Option<String>,
    enabled: bool,
}

impl Alternative {
    pub fn new(config: PathBuf, old: &Item) -> Self {
        Self {
            config,
            dir: old.dir.clone(),
            id: old.row.id.clone(),
            version: old.row.version.clone(),
            source: old.source.clone(),
            enabled: old.row.enabled,
        }
    }

    pub fn notice(&self) -> String {
        let from = self.source.as_deref().unwrap_or("a local folder or ZIP");
        format!(
            "Switches off {} v{} from {from}. Its files stay in place. The new copy keeps its on/off choice.",
            self.id, self.version
        )
    }

    pub(super) fn check(&self, staged: &Path, item: &Entry) -> Result<()> {
        let current = crate::versions::read(&self.dir)?;
        let incoming = parse(&std::fs::read_to_string(staged.join(MANIFEST_FILE))?)?;
        ensure!(
            current.id == self.id && current.version.to_string() == self.version && self.id != item.id,
            "The installed copy changed. Review it again."
        );
        ensure!(
            incoming.conflicts.iter().any(|c| c.id == self.id && c.requirement.matches(&current.version)),
            "The package does not declare the listed conflict. Nothing installed."
        );
        for (dir, id) in [(self.dir.as_path(), &self.id), (staged, &item.id)] {
            let doc = nfsmw_config::modding::manager::metadata(dir, id).context("Cannot read mod information")?;
            let title = nfsmw_config::modding::manager::title(&doc, id);
            ensure!(title.eq_ignore_ascii_case(&item.name), "The mod title changed. Review it again.");
        }
        Ok(())
    }

    /// The two switches are one settings write. No old folder, link or settings are moved.
    pub(crate) fn activate(&self, id: &str) -> Result<()> {
        let table = crate::config::read(&self.config)?;
        let settings = crate::library::choice(&toml::to_string(&table)?, &table);
        if settings.mode == ModsMode::Off {
            return Ok(());
        }
        let current = nfsmw_config::modding::policy::policy(&settings);
        ensure!(current.allows(&self.id) == self.enabled, "The old switch changed. Review it again.");
        let (_, off) = switched(&settings, &self.id, false).context("Mods are off")?;
        let (key, next) = switched(&off, id, self.enabled).context("Mods are off")?;
        let list = match key {
            ALLOWLIST_KEY => next.allowlist,
            _ => next.disabled,
        };
        write_list(&self.config, key, &list)
    }
}
