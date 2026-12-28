//! Air support in the cop manager: the helicopter takes its turn among the cop types of the wave, and appears on the cop
//! road 250 m behind the target, 20 m up. Spec: `docs/specs/ai-helicopter.md` section 2.
//!
//! The original asks the pursuit for the next cop type (`CopRequest`); the helicopter (`copheli`, one wanted) is one of
//! the wave's types, picked by its weight among the types the chase still lacks. It is allowed once its timer is spent
//! (10 s at the start of the chase, then `TimeBetweenHeliActive` after one left) and the support row's minimum delay has
//! passed; the search-mode roll can force it. `Police::heli_ask` holds those rules; this file holds the wave's side.

use blackbox_pursuit::wave;
use blackbox_roads::{Body, LaneType, NavKind, RandomSource, RoadNav, SegmentFilter};
use glam::Vec3;
use nfsmw_data::pursuit::HELICOPTER;

use super::TrafficWorld;
use super::police::heli::{Ask, HeliMode, HeliStatus, Spawn};
use crate::scenes::world::local_lights::searchlight::Sight;

/// How far above the nav's point the helicopter appears (`y += 20`).
const SPAWN_HEIGHT: f32 = 20.0;

impl TrafficWorld {
    /// At a cop spawn opportunity (the spawn timer spent and fewer cop cars active than the manager's maximum, as the
    /// original asks `CopRequest` only then): whether the helicopter is the type picked. If so its spawn is queued for the police
    /// (they place it on their next step) and the chase counts it as involved. `ground_wanted` says whether the wave still
    /// wants ground cars, which share the pick with it.
    pub(super) fn pick_helicopter(&mut self, player: &Body, ground_wanted: bool) -> bool {
        let Some(pursuit) = self.pursuit.as_ref() else { return false };
        let Some(level) = self.police.level() else { return false };
        let weight = pursuit
            .row()
            .and_then(|row| row.cops.iter().find(|c| c.name == HELICOPTER))
            .map(|c| wave::weight(c.chance));
        let have =
            |name: &str| self.cars.iter().filter(|c| c.is_cop() && c.name.eq_ignore_ascii_case(name)).count() as u32;
        let ground: u32 = match ground_wanted {
            true => pursuit
                .wave()
                .filter(|&(name, count, _)| have(name) < count)
                .map(|(_, _, chance)| wave::weight(chance))
                .sum(),
            false => 0,
        };
        let search_roll = self.rng.air.next_f32();
        let pick_roll = self.rng.air.next_f32();
        let picked = match self.police.heli_ask(level, search_roll) {
            Ask::No => false,
            Ask::Forced => true,
            Ask::Allowed => weight.is_some_and(|w| pick_roll * ((w + ground) as f32) < w as f32),
        };
        if !picked {
            return false;
        }
        let spawn = self.heli_spawn_point(player, self.police.heli_spawn_distance(level));
        self.police.queue_helicopter(spawn);
        if let Some(pursuit) = self.pursuit.as_mut() {
            pursuit.sent_helicopter();
        }
        log::info!(
            "pursuit: the helicopter is sent, {:.0} m behind the player",
            self.police.heli_spawn_distance(level)
        );
        true
    }

    /// The `pursuit heli` console command: sends the helicopter into the running chase now, the way a spawn opportunity
    /// would (it appears behind the player on the next police step). Refused without a chase, or with one already up.
    pub fn dev_send_helicopter(&mut self, player: &Body) -> Result<String, String> {
        let level = self
            .police
            .level()
            .filter(|_| self.pursuit.is_some())
            .ok_or("no chase is on (start one: pursuit <heat>)")?;
        if self.police.helicopter_present() {
            return Err("a helicopter is already in the chase".into());
        }
        let spawn = self.heli_spawn_point(player, self.police.heli_spawn_distance(level));
        self.police.queue_helicopter(spawn);
        if let Some(pursuit) = self.pursuit.as_mut() {
            pursuit.sent_helicopter();
        }
        Ok("the helicopter is sent".into())
    }

    /// Where the helicopter appears (`SpawnPursuitHelicopter`): `distance` metres along the cop road behind the target, or
    /// at the target when there is no cop road there, 20 m up, facing along the road.
    fn heli_spawn_point(&mut self, player: &Body, distance: f32) -> Spawn {
        let forward = Vec3::new(player.forward.x, 0.0, player.forward.y).normalize_or_zero();
        let back = -forward;
        let mut nav =
            RoadNav::new(NavKind::Direction, LaneType::Racing, SegmentFilter { cop: true, ..SegmentFilter::default() });
        let (mut position, facing) = match nav.init_at_point(&self.network, &self.index, player.position, back, false) {
            true => {
                nav.advance(&self.network, distance, back, &mut self.rng.air);
                (nav.position, nav.forward.with_y(0.0).normalize_or_zero())
            }
            false => (player.position, forward),
        };
        position.y += SPAWN_HEIGHT;
        Spawn { position, heading: facing.z.atan2(facing.x) }
    }

    /// The helicopter's state for the speech and the HUD: whether it has the player in sight, its fuel, its mode and its
    /// health. `None` while no helicopter flies.
    pub fn helicopter_status(&self) -> Option<HeliStatus> {
        self.police.helicopter_status()
    }

    /// The helicopter's position, nose direction and velocity in render space, for the rotor sound.
    pub fn helicopter_motion(&self) -> Option<(Vec3, Vec3, Vec3)> {
        let (position, forward, velocity) = self.police.helicopter_motion()?;
        let render = |v: Vec3| super::super::space::to_render(v.to_array());
        Some((render(position), render(forward), render(velocity)))
    }

    /// What the searchlight needs of the helicopter as it is drawn, in render space: its pose and where it looks. That is
    /// `car` while it sees the player, else the chase's last known place.
    pub(in crate::scenes::world) fn searchlight_sight(&self, car: Vec3) -> Option<Sight> {
        let status = self.police.helicopter_status()?;
        let known = self.police.heli_last_known().map(|at| super::super::space::to_render(at.to_array()));
        let seen = status.in_sight || known.is_none();
        Some(Sight {
            pose: self.police.helicopter_transform()?,
            mark: match seen {
                true => car,
                false => known.unwrap_or(car),
            },
            seen,
            leaving: status.mode == HeliMode::Leaving,
        })
    }

    /// A pursuit breaker's zone destroys the helicopter above it: only the horizontal distance counts, height is ignored
    /// (spec `ai-pursuit-roadblocks.md` section 7).
    pub(super) fn apply_breakers_to_helicopter(&mut self) {
        let Some((position, _, _)) = self.police.helicopter_motion() else { return };
        let point = glam::Vec2::new(position.x, position.z);
        if self.breaker_zones.covers(point) {
            log::info!("pursuit breaker: the helicopter is destroyed");
            self.police.helicopter_destroyed();
        }
    }
}
