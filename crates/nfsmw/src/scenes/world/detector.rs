//! What the police detector of the player's car sees: cops and the speed cameras that are still open
//! (`docs/specs/hud-pursuit-state.md`).

use glam::Vec3;
use nfsmw_data::gameplay::RaceType;

use super::WorldScene;
use super::ai::radar::nearest_camera;
use crate::hud::RadarHud;

impl WorldScene {
    /// The detector's target this frame: the nearest cop or open speed camera ahead. Nothing in a chase and in an arrest.
    pub(super) fn detector(&self) -> Option<RadarHud> {
        let player = self.players.lead()?.player_view();
        let cameras = self.open_cameras();
        let Some(traffic) = self.traffic.as_ref() else {
            return nearest_camera(player.position, player.forward, cameras);
        };
        if traffic.arrest_active() {
            return None;
        }
        traffic.radar(player.position, player.forward, cameras)
    }

    /// The speed cameras the player can still score on, in render space: the race's in a speed trap race, the career's in
    /// free roam. Other races have none.
    fn open_cameras(&self) -> Vec<Vec3> {
        match self.race.as_ref() {
            Some(race) if race.kind == RaceType::SpeedTrap => self.race_cameras().map(|(_, at)| at).collect(),
            Some(_) => Vec::new(),
            None => self.open_speed_traps(),
        }
    }
}
