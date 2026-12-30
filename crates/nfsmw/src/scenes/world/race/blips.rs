//! The race on the minimap: the next checkpoint and the other racers.

use blackbox_race::{Phase, Race};
use glam::Vec3;

use super::flow::next_gate;
use crate::hud::{CHECKPOINT, MapBlip, RACE_CAMERA, RACER};
use crate::scenes::world::{WorldScene, space};

/// The local player's unscored camera slots, in render space. Preserve the course index as
/// the emitter identity when earlier slots disappear.
fn cameras(engine: &Race) -> impl Iterator<Item = (usize, Vec3)> + '_ {
    let slots = engine
        .racers()
        .first()
        .filter(|r| !r.done() && engine.phase() != Phase::Over)
        .map_or(&[][..], |r| r.traps.slots());
    engine
        .course()
        .traps
        .iter()
        .zip(slots)
        .enumerate()
        .filter(|(_, (_, speed))| speed.is_none())
        .map(|(i, (trap, _))| (i, space::to_render(trap.zone.centre.to_array())))
}

impl WorldScene {
    pub(in crate::scenes::world) fn race_cameras(&self) -> impl Iterator<Item = (usize, Vec3)> + '_ {
        self.race
            .iter()
            .filter(|s| matches!(s.stage, super::Stage::Running))
            .filter_map(|s| s.engine.as_ref())
            .flat_map(cameras)
    }

    /// Appends the race's blips: the player's next gate (`MMICON_CHECKPOINT`) and the racers still running
    /// (`MMICON_AIRACER_n`), in the minimap's render space.
    pub(in crate::scenes::world) fn race_blips(&self, out: &mut Vec<MapBlip>) {
        if let Some(blip) = self.road_blip() {
            out.push(blip);
        }
        let Some(engine) = self.race.as_ref().and_then(|s| s.engine.as_ref()) else { return };
        let racers = engine.racers();
        let Some(me) = racers.first() else { return };
        if engine.phase() == Phase::Over || me.done() {
            return;
        }
        if self.tuning.race_checkpoints
            && !engine.config().rank_by_points
            && let Some(gate) = next_gate(engine.course(), me.progress.reached)
        {
            out.push(gate_blip(gate));
        }
        let first = out.len();
        for (_, at) in self.race_cameras() {
            out.push(MapBlip { style: RACE_CAMERA, position: [at.x, at.y], active: true, heading: None });
        }
        let player = space::to_render(me.position.to_array()).truncate();
        super::super::hud_map_icons::sort_cameras(&mut out[first..], player);
        let Some(traffic) = self.traffic.as_ref() else { return };
        for (id, racer) in racers.iter().enumerate().skip(1).filter(|(_, r)| !r.done()) {
            let at = space::to_render(racer.position.to_array());
            out.push(racer_blip(at, traffic.racer_heading(id)));
        }
    }
}

pub(super) fn racer_blip(at: Vec3, heading: Option<[f32; 2]>) -> MapBlip {
    MapBlip { style: RACER, position: [at.x, at.y], active: true, heading }
}

/// A checkpoint blip at a gate's centre (physics space).
fn gate_blip(centre: Vec3) -> MapBlip {
    let at = space::to_render(centre.to_array());
    MapBlip { style: CHECKPOINT, position: [at.x, at.y], active: true, heading: None }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_local_pass_retires_a_camera_and_remaining_ids_stay_stable() {
        use blackbox_race::{Course, RaceConfig, Sphere, Trap};
        let mut course = Course::new(Vec3::ZERO, vec![], None, 1);
        for z in [350.0, 900.0] {
            course
                .traps
                .push(Trap { zone: Sphere { centre: Vec3::new(-15.0, 7.0, z), radius: 5.0 }, threshold_kmh: 0.0 });
        }
        let mut race = Race::new(course, RaceConfig::default(), &[(true, Vec3::ZERO), (false, Vec3::ZERO)]);
        race.start_now();
        race.speed_trap(1, 0, 100.0);
        assert_eq!(cameras(&race).count(), 2);
        race.speed_trap(0, 0, 100.0);
        assert_eq!(cameras(&race).collect::<Vec<_>>(), [(1, Vec3::new(900.0, 15.0, 7.0))]);
    }

    #[test]
    fn the_checkpoint_blip_is_active_and_in_render_space() {
        // Physics (-4404.865, 209.6, 1511.8) is render (1511.8, 4404.9, 209.6).
        let blip = gate_blip(Vec3::new(-4404.865, 209.6, 1511.8));
        assert_eq!(blip.style, CHECKPOINT);
        assert!(blip.active && blip.heading.is_none());
        assert_eq!(blip.position, [1511.8, 4404.865]);
    }
}
