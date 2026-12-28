//! Opening the install with its mods: the one place where the mods start and their layers reach the install.

use std::path::Path;

use anyhow::Result;
use game_install::GameDir;

use super::backends;
use super::manager::ModManager;
use super::{Mods, content, layers, live, other_games, policy, priority, textures};
use crate::cli::ViewArgs;
use crate::settings::Settings;
use crate::settings::mods_load;

/// Open the install, start the mods, and add the `files/` folder of each loaded mod to the install as a layer. Then the
/// cars and music the mods declare are read and sealed ([`content`]), against the layers just added, and the replacement
/// textures are indexed ([`textures`]).
///
/// The mods start first, and the layers are in place before the install is returned, so every scene that clones the
/// install sees them. A mod that fails does not stop the game.
pub fn open_install(game_dir: Option<&Path>, view: &ViewArgs) -> Result<(GameDir, Mods)> {
    let _trace = blackbox_trace::scope("Start: open the install and the mods");
    let mut dir = nfsmw_data::game::open_install(game_dir)?;
    let settings = mods_load::load(view.settings_layer());
    let asked = policy::policy(&settings);
    let config_file = Settings::config_path();
    let roots = policy::roots(config_file.as_deref(), view.mods_dir.as_deref());
    let config = config_table(config_file.as_deref());
    let games = other_games::find(&config, &|name| std::env::var(name).ok(), dir.root());
    let mut offer = policy::offer().with_game_dir(dir.root());
    offer.installs = other_games::offers(&games);
    // A mod that can be switched while the game runs is loaded even when it is off; its replacements are what is off.
    let live = live::switchable(&roots, &offer, &asked);
    let policy = live::widened(asked.clone(), &live);
    let mut mods = Mods::start(offer, backends::interfaces(), &policy, &roots, policy::run_mode(view.mod_dev));
    let loaded: Vec<String> = mods.loaded().into_iter().map(|summary| summary.id).collect();
    let refused: Vec<String> = mods.rejected().iter().filter_map(|rejected| rejected.id.clone()).collect();
    let running: Vec<String> = loaded.iter().filter(|id| asked.allows(id)).cloned().collect();
    crate::parity::header::record_mods(settings.mode, &running);
    for id in loaded.iter().filter(|id| !asked.allows(id)) {
        mods.bridge().park(id, true);
    }
    let mut manager = ModManager::new(settings, config_file.clone(), &loaded, &refused);
    // The runtime found the mods once, when it started; their folders come from it, not from a second scan.
    let mut candidates = mods.loaded_candidates();
    let priorities = priority::read(&config);
    priority::apply(&mut candidates, &priorities);
    for candidate in &candidates {
        manager.describe(&candidate.manifest.id, &candidate.dir, None);
    }
    for rejected in mods.rejected() {
        if let Some(id) = &rejected.id {
            manager.describe(id, &rejected.dir, Some(&rejected.reason));
        }
    }
    manager.set_live(live);
    manager.set_priorities(priorities.clone());
    mods.set_manager(manager);
    mods.set_other_games(games);
    layers::apply(&mut dir, &layers::plan(&loaded, &candidates));
    // Where two mods change the same thing the last one wins, so the order the player gave decides that too.
    let planned = content::plan(&priority::merge_order(&loaded, &candidates, &priorities), &candidates);
    content::register(&dir, &planned);
    mods.declare(&planned);
    let game_settings = Settings::load(view.settings_layer());
    // The replacement textures: the mods' `textures/` folders and the settings' folder, before any scene loads.
    let (sources, folders) = textures::plan(&loaded, &candidates, &game_settings.hd_content);
    textures::apply(sources, folders, game_settings.hd_content.texture_max_size);
    // The language packs are mod content: the language is chosen once the mods' folders are known.
    crate::i18n::start(&dir, game_settings.language);
    mods.set_install(&dir);
    // The replacements the saved choices make are in effect before the world's first section loads: a viewer or a drive that starts at
    // once would otherwise load the shared library (where most signs, lamps and props are) with the game's own models for good.
    mods.publish_replacements();
    Ok((dir, mods))
}

/// The config file as a table; an empty one when there is none, or it does not read (the settings report that).
fn config_table(path: Option<&Path>) -> toml::Table {
    let text = path.and_then(|path| std::fs::read_to_string(path).ok());
    text.and_then(|text| text.parse().ok()).unwrap_or_default()
}
