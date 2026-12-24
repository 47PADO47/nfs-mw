//! What the host offers a mod: its game, its version and the interfaces it can provide.
//!
//! The offer is checked against manifests before anything is loaded (`requires`, `games.supported`). The interface
//! tables themselves are attached by the game's facade; until one is attached, the host answers a query with null
//! (ADR 0005 section 3, "absent").

use super::manifest::InterfaceVersion;

/// The host's side of the compatibility check.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct HostOffer {
    /// The game id, for example `mygame`. Compared with `games.supported`.
    pub game_id: String,
    /// The game version, for diagnostics.
    pub game_version: String,
    /// The interfaces the host offers, with their versions.
    pub interfaces: Vec<InterfaceOffer>,
    /// The other games the host knows, whose files a mod may read.
    pub installs: Vec<InstallOffer>,
    /// The parts of the game that can be switched and that a mod may build on.
    pub features: Vec<FeatureOffer>,
    /// The folder of the game's install, which every mod can read from its host table. Empty when the host has none.
    pub game_dir: String,
}

/// One interface the host offers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InterfaceOffer {
    /// Interface id, for example `bb.commands`.
    pub id: String,
    /// The version the host implements.
    pub version: InterfaceVersion,
}

/// Another game the host knows by an id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallOffer {
    pub id: String,
    /// What the player calls it.
    pub name: String,
    /// The folder the player gave, once it was found to hold that game.
    pub dir: Option<String>,
}

/// A part of the game a mod may build on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FeatureOffer {
    pub id: String,
    /// What the menus call it.
    pub name: String,
    pub on: bool,
}

impl HostOffer {
    /// An offer for `game_id` with no interfaces yet.
    pub fn new(game_id: &str, game_version: &str) -> Self {
        HostOffer {
            game_id: game_id.to_owned(),
            game_version: game_version.to_owned(),
            interfaces: Vec::new(),
            installs: Vec::new(),
            features: Vec::new(),
            game_dir: String::new(),
        }
    }

    /// Say where the game's install is, for the mods' host tables.
    pub fn with_game_dir(mut self, dir: &std::path::Path) -> Self {
        self.game_dir = dir.to_string_lossy().into_owned();
        self
    }

    /// Add an interface to the offer.
    pub fn with_interface(mut self, id: &str, version: InterfaceVersion) -> Self {
        self.interfaces.push(InterfaceOffer { id: id.to_owned(), version });
        self
    }

    /// The other game `id`, if the host knows it.
    pub fn install(&self, id: &str) -> Option<&InstallOffer> {
        self.installs.iter().find(|offer| offer.id == id)
    }

    /// The part `id` of the game, if this version has it.
    pub fn feature(&self, id: &str) -> Option<&FeatureOffer> {
        self.features.iter().find(|offer| offer.id == id)
    }

    /// The version the host offers for `id`, or `None` when it offers none.
    pub fn interface(&self, id: &str) -> Option<InterfaceVersion> {
        self.interfaces.iter().find(|offer| offer.id == id).map(|offer| offer.version)
    }
}
