//! `cars/<id>.toml`: a car a mod adds. The file name is the car id, and the car's files are in `files/CARS/<ID>/`.

use serde::Deserialize;

use super::bike::Bike;
use super::bike_check;
use super::components::{self, Components};
use super::cop::{self, CopClass, CopWave};
use super::customization::{self, Customization};
use super::damage_parts::{self, DamagePart, Wing};
use super::engine_sound::{self, CarEffects, EngineSound};
use super::lamp_flares::{self, LampFlare, LightBar};
use super::stats::{self, Stats};
use super::traffic::{self, Traffic};
use super::wheels::{self, WheelLayout};
use super::{ContentError, is_id};

/// Who may drive or chase with the car.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// Listed among the cars the player can drive.
    Player,
    /// Drives in the cop waves of the heat levels in [`CarManifest::heat`].
    Cop,
    /// Both.
    Both,
    /// Drives the roads as ordinary traffic, with the numbers of the `[traffic]` table ([`CarManifest::traffic`]); nobody
    /// drives or chases with it.
    Traffic,
}

impl Role {
    /// Whether the car is a player car.
    pub fn is_player(self) -> bool {
        matches!(self, Self::Player | Self::Both)
    }

    /// Whether the car is traffic only. A car of another role may be traffic too: it has a `[traffic]` table
    /// ([`CarManifest::traffic`]).
    pub fn is_traffic(self) -> bool {
        matches!(self, Self::Traffic)
    }

    /// Whether the car is a cop car.
    pub fn is_cop(self) -> bool {
        matches!(self, Self::Cop | Self::Both)
    }
}

/// What drives the car's physics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    /// A four-wheel car, built from `[stats]` (the default).
    #[default]
    Car,
    /// A two-wheel bike, built from `[bike]`.
    Bike,
}

/// A checked `cars/<id>.toml`.
#[derive(Debug, Clone, PartialEq)]
pub struct CarManifest {
    /// The car id: the file name without `.toml`, in upper case. Its folder is `files/CARS/<id>/`.
    pub id: String,
    /// Four wheels (`[stats]`) or two (`[bike]`).
    pub kind: Kind,
    pub role: Role,
    /// The heat levels whose cop waves may use the car: ascending, no repeats. Empty when the list was left out, which
    /// the game reads as every level. Always empty for a car that is not a cop.
    pub heat: Vec<u32>,
    /// The cop car's wave entries, in level order: the levels of `heat` with the default numbers and the `[[cop]]` tables
    /// with theirs. Empty when the manifest names no level (the game then reads every level, with the default numbers).
    /// Always empty for a car that is not a cop.
    pub waves: Vec<CopWave>,
    /// What kind of police unit the car is (`cop_class`). Patrol for a car that is not a cop.
    pub cop_class: CopClass,
    /// The display name, trimmed. `None` shows the car id.
    pub name: Option<String>,
    /// The brand, trimmed. `None` shows no brand.
    pub manufacturer: Option<String>,
    /// What the car is (`[stats]`): its mass, engine, gearbox, tyres and brakes, in absolute units. The engine's generic
    /// car when the table is left out, and for a bike, which is described by `bike`.
    pub stats: Stats,
    /// The installed car whose vehicle data the car drives with (`handling`), in place of `[stats]`.
    pub handling: Option<String>,
    /// The installed car whose sounds it has (`sound`), in place of `[engine_sound]` and `[car_sound]`.
    pub sound: Option<String>,
    /// What the bike is (`[bike]`): the data of the two-wheel dynamics. `Some` exactly when `kind` is [`Kind::Bike`].
    pub bike: Option<Bike>,
    /// The car's own engine loops (`[engine_sound]`), `None` for a car with no loops of its own.
    pub engine_sound: Option<EngineSound>,
    /// The car's own paints, rims and other parts (`[customization]`). `None`: the car offers none of its own.
    pub customization: Option<Customization>,
    /// The car's own recordings of its shifts, turbo, backfire and pops (`[car_sound]`). A sound it does not give is silent.
    pub car_sound: Option<CarEffects>,
    /// The parts that swing on a hinge or fall off as the car is damaged (`[[damage_parts]]`). Empty: none.
    pub damage_parts: Vec<DamagePart>,
    /// Where the car's model has its tyres (`[wheels]`), `None` to draw the wheels from `[stats]`.
    pub wheels: Option<WheelLayout>,
    /// The machine that plays the keyed animations of the parts with tracks (`[wing]`).
    pub wing: Option<Wing>,
    /// The flares and glows the car's lamps are drawn with (`[[lamp_flare]]`). Empty: the lamp markers and the game's flares.
    pub lamp_flares: Vec<LampFlare>,
    /// The siren lamps of the car's light bar (`[[light_bar]]`). Empty: the `COPLIGHT*` markers, if any.
    pub light_bars: Vec<LightBar>,
    /// How the car joins the game's traffic (`role = "traffic"`, or a `[traffic]` table next to another role). `None`: it is
    /// not traffic.
    pub traffic: Option<Traffic>,
    /// The slots the car offers and the parts it binds (`[[slot]]`, `[parts]`, ADR 0014). `None`: the car has no components.
    pub components: Option<Components>,
}

/// The file as serde reads it. Unknown keys are an error, so a key the game does not support (an `[override]`
/// table, say) refuses the car with the key named in the reason, rather than being ignored.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    #[serde(default)]
    kind: RawKind,
    #[serde(default)]
    role: RawRole,
    #[serde(default)]
    heat: Option<Vec<u32>>,
    #[serde(default)]
    cop: Option<Vec<cop::RawWave>>,
    #[serde(default)]
    cop_class: Option<CopClass>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    manufacturer: Option<String>,
    #[serde(default)]
    stats: Option<stats::Raw>,
    #[serde(default)]
    handling: Option<String>,
    #[serde(default)]
    sound: Option<String>,
    #[serde(default)]
    bike: Option<Bike>,
    #[serde(default)]
    engine_sound: Option<engine_sound::Raw>,
    #[serde(default)]
    customization: Option<customization::Raw>,
    car_sound: Option<engine_sound::RawEffects>,
    #[serde(default)]
    damage_parts: Option<Vec<damage_parts::Raw>>,
    #[serde(default)]
    wheels: Option<wheels::Raw>,
    wing: Option<damage_parts::RawWing>,
    #[serde(default)]
    lamp_flare: Option<Vec<lamp_flares::RawFlare>>,
    #[serde(default)]
    light_bar: Option<Vec<lamp_flares::RawBar>>,
    #[serde(default)]
    traffic: Option<traffic::Raw>,
    #[serde(default)]
    slot: Option<Vec<blackbox_components::Slot>>,
    #[serde(default)]
    parts: Option<std::collections::BTreeMap<String, components::RawPart>>,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum RawKind {
    #[default]
    Car,
    Bike,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(rename_all = "lowercase")]
enum RawRole {
    #[default]
    Player,
    Cop,
    Both,
    Traffic,
}

impl From<RawRole> for Role {
    fn from(role: RawRole) -> Self {
        match role {
            RawRole::Player => Role::Player,
            RawRole::Cop => Role::Cop,
            RawRole::Both => Role::Both,
            RawRole::Traffic => Role::Traffic,
        }
    }
}

/// Parse `cars/<stem>.toml`. `stem` is the file name without its extension and becomes the car id.
pub fn parse(stem: &str, text: &str) -> Result<CarManifest, ContentError> {
    let raw: Raw = toml::from_str(text).map_err(|error| ContentError::Parse(error.to_string()))?;
    validate(stem, raw)
}

fn validate(stem: &str, raw: Raw) -> Result<CarManifest, ContentError> {
    if !is_id(stem) {
        return Err(ContentError::InvalidId(stem.to_owned()));
    }
    let role = Role::from(raw.role);
    let heat = heat(raw.heat, role)?;
    if !role.is_cop() && (raw.cop.is_some() || raw.cop_class.is_some()) {
        return Err(ContentError::HeatWithoutCop);
    }
    let waves = cop::check(&heat, raw.cop)?;
    let cop_class = raw.cop_class.unwrap_or_default();
    let name = checked_text(raw.name, ContentError::InvalidName)?;
    let manufacturer = checked_text(raw.manufacturer, ContentError::InvalidManufacturer)?;
    let kind = match raw.kind {
        RawKind::Car => Kind::Car,
        RawKind::Bike => Kind::Bike,
    };
    let bike = bike_check::check(raw.bike)?;
    match (kind, bike.is_some()) {
        (Kind::Car, true) => return Err(ContentError::BikeWithoutKind),
        (Kind::Bike, false) => return Err(ContentError::BikeWithoutTable),
        _ => {}
    }
    let handling = installed_car("handling", raw.handling, raw.stats.is_some(), kind)?;
    let sound = installed_car("sound", raw.sound, raw.engine_sound.is_some() || raw.car_sound.is_some(), kind)?;
    // A bike is described by `[bike]`; a `[stats]` table next to it is not read.
    let stats = match kind {
        Kind::Car => stats::check(raw.stats)?,
        Kind::Bike => Stats::default(),
    };
    let engine_sound = engine_sound::check(raw.engine_sound)?;
    let customization = customization::check(raw.customization)?;
    let car_sound = engine_sound::check_effects(raw.car_sound)?;
    let damage_parts = damage_parts::check(raw.damage_parts)?;
    let wheels = wheels::check(raw.wheels, kind == Kind::Bike)?;
    let wing = damage_parts::check_wing(raw.wing, &damage_parts)?;
    let lamp_flares = lamp_flares::check_flares(raw.lamp_flare)?;
    let light_bars = lamp_flares::check_bars(raw.light_bar)?;
    let traffic = traffic::check(raw.traffic, role.is_traffic())?;
    let components = components::check(raw.slot, raw.parts)?;
    if kind == Kind::Bike {
        if role != Role::Player || traffic.is_some() {
            return Err(ContentError::BikeNotPlayer);
        }
        if customization.as_ref().is_some_and(|table| !table.rims.is_empty()) {
            return Err(ContentError::BikeRims);
        }
    }
    Ok(CarManifest {
        id: stem.to_ascii_uppercase(),
        kind,
        role,
        heat,
        waves,
        cop_class,
        name,
        manufacturer,
        stats,
        handling,
        sound,
        bike,
        engine_sound,
        customization,
        car_sound,
        damage_parts,
        wheels,
        wing,
        lamp_flares,
        light_bars,
        traffic,
        components,
    })
}

/// The installed car a `key` names, in upper case. It takes the place of the car's own tables, so it is refused next to them
/// (`own`), and a bike has no use for one.
fn installed_car(
    key: &'static str,
    name: Option<String>,
    own: bool,
    kind: Kind,
) -> Result<Option<String>, ContentError> {
    let Some(name) = name else { return Ok(None) };
    if !is_id(&name) {
        return Err(ContentError::InvalidInstalledCar(key, name));
    }
    if own || kind == Kind::Bike {
        return Err(ContentError::InstalledCarConflict(key));
    }
    Ok(Some(name.to_ascii_uppercase()))
}

/// The heat levels. A list left out is no list (empty). A list needs a cop role, names only levels from 1, and has no
/// repeats.
fn heat(levels: Option<Vec<u32>>, role: Role) -> Result<Vec<u32>, ContentError> {
    let Some(mut levels) = levels else { return Ok(Vec::new()) };
    if !role.is_cop() {
        return Err(ContentError::HeatWithoutCop);
    }
    if levels.is_empty() {
        return Err(ContentError::EmptyHeat);
    }
    if let Some(&level) = levels.iter().find(|&&level| level == 0) {
        return Err(ContentError::InvalidHeat(level));
    }
    levels.sort_unstable();
    if let Some(pair) = levels.windows(2).find(|pair| pair[0] == pair[1]) {
        return Err(ContentError::RepeatedHeat(pair[0]));
    }
    Ok(levels)
}

/// Trim a text field and refuse one that is empty or has a control character. A left-out field stays `None`.
pub(super) fn checked_text(
    value: Option<String>,
    refuse: fn(String) -> ContentError,
) -> Result<Option<String>, ContentError> {
    let Some(text) = value else { return Ok(None) };
    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().any(char::is_control) {
        return Err(refuse(text));
    }
    Ok(Some(trimmed.to_owned()))
}
