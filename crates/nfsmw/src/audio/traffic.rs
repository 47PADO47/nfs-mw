//! Ordered traffic producers and their authored modules. Spec: authored-traffic-audio.md.
mod controller;
mod emitter;
pub(in crate::audio) mod mixer;
mod racer;
#[cfg(test)]
mod racer_tests;
mod selection;
#[cfg(test)]
mod tests;

use super::{Audio, AudioView};
pub(super) use controller::TrafficAudio;
use glam::Vec3;

pub const HORN_BANK: &str = "IG_GLOBAL/ENV_COMMON_MB.abk";
pub const WHOOSH_BANK: &str = "IG_GLOBAL/Stitch_Whoosh_MB.abk";
pub(super) const ENGINE_BANK: &str = "IG_GLOBAL/TRAFFIC_MB.abk";

/// Installed IDs belong to class data, never directly to a bank sample index.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TrafficProfile {
    pub horn: Option<u32>,
    pub engine: Option<u32>,
    pub whoosh: Option<u32>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrafficEmitter {
    pub id: u32,
    /// Persistent sound identity used by impact contacts, independent of the render slot.
    pub body: u64,
    pub profile: TrafficProfile,
    pub position: Vec3,
    pub forward: Vec3,
    pub velocity: Vec3,
}

/// A race opponent heard through its own engine voice (the original's AI-racer context), never through the traffic
/// horn, traffic engine or drive-by whoosh producers. Spec: `authored-traffic-audio.md` "Actor roles".
#[derive(Debug, Clone, PartialEq)]
pub struct RacerEmitter {
    pub id: u32,
    /// Persistent sound identity used by impact contacts, independent of the render slot.
    pub body: u64,
    /// The `pvehicle` record whose engine sound set it plays (`carreragt`).
    pub car: String,
    pub position: Vec3,
    pub forward: Vec3,
    pub velocity: Vec3,
    /// Physics RPM between idle (0) and the red line (1).
    pub rpm_pct: f32,
    /// Throttle, 0 to 1.
    pub throttle: f32,
    pub wheels_on_ground: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TrafficFrame {
    pub dt: f32,
    pub listener_position: Vec3,
    pub listener_forward: Vec3,
    pub listener_velocity: Vec3,
    /// Traffic-context cars: horns, traffic engine loops and drive-by whooshes.
    pub emitters: Vec<TrafficEmitter>,
    /// Race opponents: engine voices only.
    pub racers: Vec<RacerEmitter>,
}

/// Ordered events followed by a complete snapshot of the same simulation step.
#[derive(Debug, Clone, PartialEq)]
pub enum TrafficSound {
    NearMiss { emitter: u32, relative_speed: f32 },
    Frame(TrafficFrame),
}

impl Audio {
    /// Starts decoding the sounds the traffic cars play (horns, engines, whooshes) when the first traffic reaches the
    /// audio, so their first plays are decoded already. A no-op without a sound device; each bank goes once.
    pub(super) fn preload_traffic_banks(&mut self) {
        if !self.available() {
            return;
        }
        for bank in [HORN_BANK, WHOOSH_BANK, ENGINE_BANK] {
            self.decoder.preload(&self.dir, bank, super::decode_worker::Preload::Tables);
        }
    }

    pub fn update_traffic(&mut self, sounds: Vec<TrafficSound>, view: AudioView) {
        self.moments.follow_vehicle(&sounds);
        let view = self.mix_view(view);
        let mut traffic = std::mem::take(&mut self.traffic);
        traffic.update(self, sounds, view);
        self.traffic = traffic;
    }

    pub fn stop_traffic(&mut self) {
        self.traffic = TrafficAudio::default();
    }
}
