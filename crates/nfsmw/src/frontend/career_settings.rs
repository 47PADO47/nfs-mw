//! Lays the settings of the played career over the player's own, every frame between the menus and the scene
//! (`docs/specs/career-player-options.md`).

use bevy_ecs::prelude::*;

use super::flow::Frontend;
use crate::career::player_options;
use crate::settings::{CareerLayer, Settings};

/// The career whose settings were looked up last, and its layer when it has settings of its own.
#[derive(Default)]
pub(super) struct Followed {
    alias: Option<String>,
    layer: Option<CareerLayer>,
}

impl Followed {
    /// Looks the career up again: a new career may have taken the place of the one of the same name.
    pub(super) fn forget(&mut self) {
        self.alias = None;
    }
}

pub(super) fn follow(mut fe: ResMut<Frontend>, mut settings: ResMut<Settings>) {
    let played = fe.career.with(|career| career.alias.clone());
    let same = fe.career_settings.alias == played;
    if same && fe.career_settings.layer.is_none() {
        return;
    }
    let fe = &mut *fe;
    if same && let Some(layer) = &mut fe.career_settings.layer {
        // What the menus changed belongs to the career, not to the config file.
        fe.changed = fe.changed.without_career_keys();
        layer.follow(&settings, fe.save);
        return;
    }
    if let Some(mut layer) = fe.career_settings.layer.take() {
        fe.changed = fe.changed.without_career_keys();
        layer.follow(&settings, fe.save);
        layer.close(&mut settings);
    }
    let path = played.as_deref().zip(fe.profiles.as_ref()).and_then(|(alias, dir)| dir.options_path(alias).ok());
    let found = path.and_then(|path| Some((player_options::read(&path)?, path)));
    fe.career_settings.layer = found.map(|(values, path)| CareerLayer::open(path, values, &mut settings));
    fe.career_settings.alias = played;
}
