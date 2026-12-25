//! What the loaded mods say of roads: `roads/<name>.toml` names road textures and sets how the road options of F8 show on
//! them (`docs/modding/api-roads.md`, `docs/specs/road-surface-detail.md`, "Looks").

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock, PoisonError};

use anyhow::{Result, ensure};
use blackbox_gfx::{MAX_ROAD_LOOKS, RoadLook, RoadTraits};
use blackbox_hash::bstring_hash;
use serde::Deserialize;

use super::{ModDir, mod_dirs, toml_files};
use crate::scenes::world::materials::road_surface::palmont;

pub(crate) const FOLDER: &str = "roads";

/// The looks the game has itself: Rockport's is what the options say, and the second is Palmont's.
const ROCKPORT: &str = "rockport";
pub(crate) const PALMONT: u8 = 1;
const PALMONT_NAME: &str = "palmont";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    /// The look the textures get and the amounts are of: one of the game's, or a name of its own.
    look: String,
    #[serde(default)]
    asphalt: Vec<Named>,
    #[serde(default)]
    marking: Vec<Named>,
    #[serde(default)]
    concrete: Vec<Named>,
    #[serde(default)]
    concrete_marking: Vec<Named>,
    #[serde(default)]
    amounts: Amounts,
    /// What brings these roads to the colour of Rockport's where they come out of them, in linear light.
    join_tint: Option<[f32; 3]>,
}

/// A texture by its stored name or its hash.
#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Named {
    Hash(u32),
    Name(String),
}

impl Named {
    fn hash(&self) -> u32 {
        match self {
            Self::Hash(hash) => *hash,
            Self::Name(name) => bstring_hash(&name.to_ascii_uppercase()),
        }
    }
}

/// How much of each effect: a number, or the setting of the mod that says it.
#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct Amounts {
    tone: Option<Amount>,
    wheel_paths: Option<Amount>,
    paint_wear: Option<Amount>,
    stains: Option<Amount>,
    skids: Option<Amount>,
    leaves: Option<Amount>,
    detail: Option<Amount>,
    brightness: Option<Amount>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Amount {
    Number(f32),
    Setting(String),
}

impl Amounts {
    /// Put the amounts given into `look`; `ask` reads a setting. One that is not there or not a number changes nothing.
    fn put(&self, look: &mut RoadLook, ask: impl Fn(&str) -> Option<f32>) {
        let pairs = [
            (&self.tone, &mut look.tone),
            (&self.wheel_paths, &mut look.wheel_paths),
            (&self.paint_wear, &mut look.paint_wear),
            (&self.stains, &mut look.stains),
            (&self.skids, &mut look.skids),
            (&self.leaves, &mut look.leaves),
            (&self.detail, &mut look.detail),
            (&self.brightness, &mut look.brightness),
        ];
        for (amount, out) in pairs {
            let value = match amount {
                None => continue,
                Some(Amount::Number(value)) => Some(*value),
                Some(Amount::Setting(setting)) => ask(setting),
            };
            if let Some(value) = value.filter(|value| value.is_finite()) {
                *out = value.clamp(0.0, 4.0);
            }
        }
    }
}

/// The amounts one file of the mod `owner` gives the look numbered `look`.
#[derive(Debug)]
struct Layer {
    owner: String,
    look: usize,
    amounts: Amounts,
    join_tint: Option<[f32; 3]>,
}

/// Every mod's roads, in load order: a later mod's word on a texture or an amount is the one that counts.
#[derive(Debug)]
struct Catalog {
    names: Vec<String>,
    /// Whether the texture has paint on it, and whose road it is.
    textures: HashMap<u32, (bool, RoadTraits)>,
    layers: Vec<Layer>,
}

impl Default for Catalog {
    fn default() -> Self {
        Self { names: vec![ROCKPORT.to_owned(), PALMONT_NAME.to_owned()], textures: HashMap::new(), layers: Vec::new() }
    }
}

impl Catalog {
    fn read(mods: &[ModDir]) -> Self {
        let mut catalog = Self::default();
        for m in mods {
            for path in toml_files(&m.dir.join(FOLDER)) {
                let read = std::fs::read_to_string(&path).map_err(anyhow::Error::from);
                if let Err(error) = read.and_then(|text| catalog.add(&m.id, &text)) {
                    log::warn!("mod {}: {} is not used: {error:#}", m.id, path.display());
                }
            }
        }
        catalog
    }

    fn add(&mut self, owner: &str, text: &str) -> Result<()> {
        let manifest: Manifest = toml::from_str(text)?;
        ensure!(manifest.format == 1, "format {} is not known", manifest.format);
        let look = self.look(&manifest.look)?;
        let kinds = [
            (&manifest.asphalt, false, false),
            (&manifest.marking, true, false),
            (&manifest.concrete, false, true),
            (&manifest.concrete_marking, true, true),
        ];
        for (list, painted, concrete) in kinds {
            let road = RoadTraits { look: look as u8, concrete };
            self.textures.extend(list.iter().map(|texture| (texture.hash(), (painted, road))));
        }
        let (amounts, join_tint) = (manifest.amounts, manifest.join_tint);
        self.layers.push(Layer { owner: owner.to_owned(), look, amounts, join_tint });
        Ok(())
    }

    /// The number of the look called `name`, which is a new one when there is none yet.
    fn look(&mut self, name: &str) -> Result<usize> {
        if let Some(known) = self.names.iter().position(|known| known == name) {
            return Ok(known);
        }
        ensure!(self.names.len() < MAX_ROAD_LOOKS, "{MAX_ROAD_LOOKS} looks are the most");
        self.names.push(name.to_owned());
        Ok(self.names.len() - 1)
    }

    /// The looks with the settings as `ask` reads them and without the mods that are `off`.
    fn looks(&self, ask: impl Fn(&str, &str) -> Option<f32>, off: impl Fn(&str) -> bool) -> [RoadLook; MAX_ROAD_LOOKS] {
        let mut looks = built_in();
        for layer in self.layers.iter().filter(|layer| !off(&layer.owner)) {
            let look = &mut looks[layer.look];
            layer.amounts.put(look, |setting| ask(&layer.owner, setting));
            if let Some(tint) = layer.join_tint.filter(|tint| tint.iter().all(|v| (0.0..=4.0).contains(v))) {
                look.join_tint = tint;
            }
        }
        looks
    }
}

fn built_in() -> [RoadLook; MAX_ROAD_LOOKS] {
    let mut looks = [RoadLook::default(); MAX_ROAD_LOOKS];
    looks[usize::from(PALMONT)] = palmont::look();
    looks
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::read(mod_dirs()))
}

/// What a mod says of the texture `hash`: whether it has paint on it, and whose road it is.
pub(crate) fn texture(hash: u32) -> Option<(bool, RoadTraits)> {
    catalog().textures.get(&hash).copied()
}

static LOOKS: Mutex<Option<[RoadLook; MAX_ROAD_LOOKS]>> = Mutex::new(None);

/// Work the looks out from the mods' settings as they are now (`ask`), without the mods that are `off`.
pub(crate) fn publish(ask: impl Fn(&str, &str) -> Option<f32>, off: impl Fn(&str) -> bool) {
    let looks = catalog().looks(ask, off);
    *LOOKS.lock().unwrap_or_else(PoisonError::into_inner) = Some(looks);
}

/// The looks for the renderer.
pub(crate) fn looks() -> [RoadLook; MAX_ROAD_LOOKS] {
    LOOKS.lock().unwrap_or_else(PoisonError::into_inner).unwrap_or_else(built_in)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROADS: &str = "format = 1\nlook = \"palmont\"\nmarking = [\"trn_new_yl\"]\nconcrete = [0x1234]\n\
        join_tint = [1.2, 1.1, 1.0]\n[amounts]\nleaves = \"litter\"\nstains = 2.0\nskids = \"gone\"\n";

    #[test]
    fn a_mod_names_roads_and_binds_amounts_to_its_settings() {
        let mut catalog = Catalog::default();
        catalog.add("a.roads", ROADS).unwrap();
        let road = RoadTraits { look: PALMONT, concrete: false };
        assert_eq!(catalog.textures.get(&bstring_hash("TRN_NEW_YL")), Some(&(true, road)));
        assert_eq!(catalog.textures.get(&0x1234), Some(&(false, RoadTraits { concrete: true, ..road })));
        let ask = |owner: &str, setting: &str| (owner == "a.roads" && setting == "litter").then_some(0.75);
        let looks = catalog.looks(ask, |_| false);
        let look = looks[usize::from(PALMONT)];
        assert_eq!((look.leaves, look.stains, look.join_tint), (0.75, 2.0, [1.2, 1.1, 1.0]));
        assert_eq!(look.skids, palmont::look().skids, "a setting that is not there changes nothing");
        assert_eq!(looks[0], RoadLook::default(), "Rockport is as it was");
        assert_eq!(catalog.looks(ask, |_| true), built_in(), "a mod that is off says nothing");
    }

    #[test]
    fn looks_are_shared_by_name_and_limited() {
        let mut catalog = Catalog::default();
        let file = |look: &str| format!("format = 1\nlook = \"{look}\"");
        for look in ["rockport", "tokyo", "tokyo", "fairhaven"] {
            catalog.add("a", &file(look)).unwrap();
        }
        assert_eq!(catalog.layers.iter().map(|layer| layer.look).collect::<Vec<_>>(), [0, 2, 2, 3]);
        assert!(catalog.add("a", &file("fifth")).is_err());
        assert!(catalog.add("a", "format = 1\nlook = \"tokyo\"\ncolour = 1").is_err());
    }
}
