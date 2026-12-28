//! Optional career capabilities are declared only by loaded content mods.
use super::ModDir;
use std::sync::OnceLock;

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Options {
    pub rematches: bool,
    pub expanded_garage: bool,
    pub finish_lab: bool,
}
static OPTIONS: OnceLock<Options> = OnceLock::new();

pub(crate) fn active() -> Options {
    OPTIONS.get().copied().unwrap_or_default()
}

impl Options {
    fn include(&mut self, table: &toml::Value) {
        let on = |key: &str| table.get("career").and_then(|v| v.get(key)).and_then(toml::Value::as_bool) == Some(true);
        self.rematches |= on("blacklist_rematches");
        self.expanded_garage |= on("expanded_garage");
        self.finish_lab |=
            table.get("garage").and_then(|v| v.get("finish_lab")).and_then(toml::Value::as_bool) == Some(true);
    }
}
pub(super) fn register(mods: &[ModDir]) {
    let mut options = Options::default();
    for entry in mods {
        if let Some(table) = crate::modding::manager::metadata(&entry.dir, &entry.id) {
            options.include(&table);
        }
    }
    log::info!("career mods: {options:?}");
    let _ = OPTIONS.set(options);
}

use nfsmw_career::carlot::Limits;
pub(crate) fn garage_limits(players: usize, expanded: bool) -> Limits {
    if expanded {
        return Limits::COOP;
    }
    Limits::for_players(players)
}

#[test]
fn independent_mods_can_combine_without_overriding_each_other() {
    let mut options = Options::default();
    options.include(&toml::from_str("[career]\nblacklist_rematches=true").unwrap());
    assert!(options.rematches && !options.expanded_garage);
    options.include(&toml::from_str("[career]\nexpanded_garage=true\nblacklist_rematches=false").unwrap());
    assert!(options.rematches && options.expanded_garage);
}

#[test]
fn garage_finishes_require_an_explicit_opt_in() {
    let mut options = Options::default();
    options.include(&toml::from_str("[garage]\nfinish_lab='true'").unwrap());
    assert!(!options.finish_lab);
    options.include(&toml::from_str("[garage]\nfinish_lab=true").unwrap());
    options.include(&toml::from_str("[garage]\nfinish_lab=false").unwrap());
    assert!(options.finish_lab && !options.rematches && !options.expanded_garage);
}
