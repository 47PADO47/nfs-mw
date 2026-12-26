//! Lamp marker roles. Player appearance uses the installed profiles in `car_light_flares`.
use blackbox_hash::bstring_hash;
use glam::{Mat4, Vec3};
use nfsmw_data::car::CarModel;

use crate::garage::vehicle_lighting::{Daytime, Optics};
mod aperture;
mod damage;
mod indicators;
#[cfg(test)]
mod lamp_sheet;
#[cfg(test)]
mod mod_car_tests;
mod truck_tails;
use damage::marker_flags;
pub use indicators::Indicator;
#[cfg(test)]
pub(in crate::scenes::world) use indicators::{Lens, Point};

const HEAD_MARKERS: [&str; 3] = ["LEFT_HEADLIGHT", "CENTRE_HEADLIGHT", "RIGHT_HEADLIGHT"];
const TAIL_MARKERS: [&str; 2] = ["LEFT_BRAKELIGHT", "RIGHT_BRAKELIGHT"];
const CENTRE_MARKERS: [&str; 2] = ["BRAKELIGHT_CENTRE", "CENTRE_BRAKELIGHT"];
/// `CENTRE_REVERSE` is an extension for a mod car whose reverse lamp sits on the centre plane (it has no damage bit).
const REVERSE_MARKERS: [&str; 3] = ["LEFT_REVERSE", "RIGHT_REVERSE", "CENTRE_REVERSE"];
/// The cop light bar: red lamps and blue lamps.
const SIREN_RED: [&str; 1] = ["COPLIGHTRED"];
const SIREN_BLUE: [&str; 1] = ["COPLIGHTBLUE"];
/// Two markers closer than this (metres) are the same lamp, seen in two solids.
const SAME_LAMP: f32 = 0.01;
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Head,
    Daytime,
    Tail,
    Reverse,
    CentreBrake,
    /// A cop light bar lamp: red (true) or blue.
    Siren(bool),
    SirenBright(bool),
    SirenWhite,
    SirenOrange,
}

/// One lamp: its place in the car model's frame, metres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Lamp {
    pub at: Vec3,
    pub direction: Vec3,
    pub kind: Kind,
    /// Original VehicleFX identity; zero for markers without a mapped light flag.
    pub flags: u32,
}

/// What lights the lamps of a car at one moment.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct LampState {
    /// Original independent broken-light bits, applied after normal lamp admission.
    pub broken: u32,
    /// Enabled original VehicleFX emergency-light bits; waveform uses `time`.
    pub emergency: u32,
    /// The brake pedal, 0 to 1.
    pub brake: f32,
    /// Cosmetic side-lamp illumination. Never changes brake input or the centre lamp.
    pub nos_glow: f32,
    pub reverse: bool,
    /// Driver steering, retained in the feed; it does not control racer lamps.
    pub steer: f32,
    /// The headlights are on.
    pub headlights: bool,
    /// Enhanced cycle uses separate running and stop lamp levels.
    pub adaptive: bool,
    pub(crate) optics: Optics,
    pub(crate) blend: Option<f32>,
    pub(crate) separate: bool,
    /// Front conspicuity lamps only, with no projected beam or rear running light.
    pub daytime_running: bool,
    /// Optional enhanced optics; original flare profiles remain unchanged when false.
    pub enhanced: bool,
    /// How bright the left and the right indicators are, 0 to 1; `None` for a side that does not signal.
    pub indicators: [Option<f32>; 2],
    /// Simulated seconds, for the blinking.
    pub time: f32,
    /// Every lamp is dark whatever the rest says: the engine is off (`bb.engine`). Off for every car in the stock game.
    pub dark: bool,
}

impl LampState {
    pub(super) fn front_level(self) -> f32 {
        let beam = self.beam_level();
        let dimmed =
            self.optics.daytime == Daytime::Dimmed || (self.optics.daytime == Daytime::Separate && !self.separate);
        beam + f32::from(dimmed) * self.day_level() * 0.30
    }

    pub(super) fn tint_head(self, color: &mut [u8; 4]) {
        for (channel, tint) in color.iter_mut().zip(self.optics.tint()) {
            *channel = (f32::from(*channel) * tint.sqrt()).round() as u8;
        }
    }

    pub(super) fn day_level(self) -> f32 {
        if self.dark || !(self.daytime_running || self.blend.is_some()) {
            return 0.0;
        }
        1.0 - self.beam_level()
    }

    pub(super) fn beam_level(self) -> f32 {
        if self.dark {
            return 0.0;
        }
        self.blend.unwrap_or(f32::from(self.headlights))
    }

    /// The cached shared brake surfaces cannot remain ON when every original brake bit is broken.
    pub fn brake_surfaces_on(self) -> bool {
        self.brake > 0.0 && self.broken & 56 != 56 && !self.dark
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct CarLights {
    lamps: Vec<Lamp>,
    apertures: Vec<aperture::Aperture>,
    dedicated_daytime: bool,
    truck_flares: Option<Vec<Lamp>>,
    indicators: Vec<Indicator>,
}

impl CarLights {
    /// The lamps of every placed solid of `model`.
    pub fn for_model(model: &CarModel) -> Self {
        let heads = HEAD_MARKERS.map(bstring_hash);
        let daytime =
            ["LEFT_DRL", "RIGHT_DRL", "LEFT_DAYTIME_RUNNING_LIGHT", "RIGHT_DAYTIME_RUNNING_LIGHT"].map(bstring_hash);
        let tails = TAIL_MARKERS.map(bstring_hash);
        let reverses = REVERSE_MARKERS.map(bstring_hash);
        let centres = CENTRE_MARKERS.map(bstring_hash);
        let reds = SIREN_RED.map(bstring_hash);
        let blues = SIREN_BLUE.map(bstring_hash);
        let mut lamps: Vec<Lamp> = Vec::new();
        for placement in &model.placements {
            let Some(solid) = model.solids.get(&placement.solid) else { continue };
            for marker in &solid.markers {
                let hash = marker.name_hash;
                let mut kinds = Vec::new();
                if heads.contains(&hash) {
                    kinds.push(Kind::Head);
                }
                if daytime.contains(&hash) {
                    kinds.push(Kind::Daytime);
                }
                if tails.contains(&hash) {
                    kinds.push(Kind::Tail);
                }
                if reverses.contains(&hash) {
                    kinds.push(Kind::Reverse);
                }
                if centres.contains(&hash) {
                    kinds.push(Kind::CentreBrake);
                }
                if reds.contains(&hash) {
                    kinds.push(Kind::Siren(true));
                }
                if blues.contains(&hash) {
                    kinds.push(Kind::Siren(false));
                }
                for (name, kind) in [
                    ("COPLIGHTBRIGHTRED", Kind::SirenBright(true)),
                    ("COPLIGHTBRIGHTBLUE", Kind::SirenBright(false)),
                    ("COPLIGHTWHITE", Kind::SirenWhite),
                    ("COPLIGHTORANGE", Kind::SirenOrange),
                ] {
                    if hash == bstring_hash(name) {
                        kinds.push(kind);
                    }
                }
                let frame = placement.transform * Mat4::from_cols_array(&marker.matrix);
                let at = frame.w_axis.truncate();
                let direction = frame.z_axis.truncate().normalize_or_zero();
                for kind in kinds {
                    if lamps.iter().any(|l| l.kind == kind && l.at.distance(at) < SAME_LAMP) {
                        continue;
                    }
                    lamps.push(Lamp { at, direction, kind, flags: marker_flags(hash) });
                }
            }
        }
        let apertures = aperture::collect(model, &lamps);
        let dedicated_daytime = lamps.iter().any(|l| l.kind == Kind::Daytime);
        let truck_flares = truck_tails::fit(model, &lamps);
        let indicators = indicators::find(model, truck_flares.as_deref().unwrap_or(&lamps), model.driving_lods.traffic);
        Self { lamps, apertures, dedicated_daytime, truck_flares, indicators }
    }

    pub(super) fn has_daytime(&self) -> bool {
        self.dedicated_daytime
    }

    pub(super) fn has_truck_mounts(&self) -> bool {
        self.truck_flares.is_some()
    }

    pub(super) fn flare_lamps(&self, adaptive: bool) -> &[Lamp] {
        if adaptive && let Some(lamps) = &self.truck_flares {
            return lamps;
        }
        &self.lamps
    }

    pub fn lamps(&self) -> &[Lamp] {
        &self.lamps
    }

    /// The indicators, in the model's frame.
    pub fn indicators(&self) -> &[Indicator] {
        &self.indicators
    }

    #[cfg(test)]
    pub(in crate::scenes::world) fn new(lamps: Vec<Lamp>) -> Self {
        let dedicated_daytime = lamps.iter().any(|l| l.kind == Kind::Daytime);
        Self { lamps, apertures: Vec::new(), dedicated_daytime, truck_flares: None, indicators: Vec::new() }
    }

    #[cfg(test)]
    pub(in crate::scenes::world) fn with_indicators(self, indicators: Vec<Indicator>) -> Self {
        Self { indicators, ..self }
    }
}
