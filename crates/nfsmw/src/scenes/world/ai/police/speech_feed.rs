//! The chase as the police radio reads it: the cops (sight, distance, formation slot, health), the helicopter, the
//! roadblock, the player's heading and road, and how the pursuit stands. Child of `police`, so it reads the police and
//! the traffic directly; the machine that uses it is in `audio/chase/radio`.
//!
//! What the world cannot tell is approximated or left out, and said so: a cop's sight is the world's sight test applied
//! to that cop's range and cone (no second ray cast), "in view" is that sight within 150 m (the world has no camera
//! test), and a cop is "in formation" when the formation gives it a slot.

use blackbox_pursuit::CooldownStatus;
use blackbox_roads::{SegmentFilter, closest_segment};
use glam::{Vec2, Vec3};

use super::*;
use crate::audio::{CopFeed, Formation as FeedFormation, HeliFeed, PlayerFeed, RoadblockFeed, SpeechFeed, StatusFeed};
use crate::scenes::world::ai::car::Role;

/// Metres within which a cop that sees the player also counts as on the player's screen (an approximation).
const IN_VIEW_RANGE: f32 = 150.0;
/// Metres from a formation slot at which a cop counts as in position (the same figure as the busted timer's gap).
const IN_POSITION: f32 = 4.0;
/// The helicopter's id in the feed (the cars use their render ids, which count up from 1).
const HELI_ID: u32 = u32::MAX;
/// The id of a roadblock: the roadblock's cars carry no shared id, so the nearest car's key stands for it.
const NO_ROADBLOCK: u32 = 0;

fn feed_formation(formation: Option<Formation>) -> FeedFormation {
    match formation {
        Some(Formation::Pit) => FeedFormation::Pit,
        Some(Formation::BoxIn) => FeedFormation::BoxIn,
        Some(Formation::RollingBlock) => FeedFormation::RollingBlock,
        Some(Formation::Herd) => FeedFormation::Herd,
        Some(Formation::StaggerFollow) => FeedFormation::StaggerFollow,
        Some(Formation::Follow) | None => FeedFormation::Follow,
    }
}

impl super::super::TrafficWorld {
    /// The feed with the speech's part filled in from the world.
    pub(super) fn with_speech_feed(&self, mut feed: crate::audio::PursuitFeed) -> crate::audio::PursuitFeed {
        feed.speech = self.speech_feed();
        feed.speech.events = self.speech_watch.log;
        feed
    }

    /// Remembers the player's view of this frame for the radio.
    pub(super) fn note_speech_view(&mut self, player: &PlayerView) {
        self.speech_view = Some(*player);
        let at = Vec3::from_array(space::to_physics(player.position));
        let heading = Vec3::from_array(space::to_physics(player.forward)).normalize_or_zero();
        self.watch_view(at, heading);
    }

    fn speech_feed(&self) -> SpeechFeed {
        let context = self.police.pursuit_context();
        let status = StatusFeed {
            perp_in_sight: self.police.is_perp_in_sight(),
            cooling_down: self.police.cooldown_status() == CooldownStatus::CoolDown,
            formation: feed_formation(self.police.last_formation()),
            collapse_active: self.collapse_active(),
            finisher_active: self.police.finisher_running(),
            evade_level: self.police.evade_level(),
            busted: self.police.busted_meter(),
            infractions: *self.police.infractions(),
            pursuit_race: context.racing && context.pursuit_event,
        };
        let mut out = SpeechFeed { status, ..Default::default() };
        let Some(view) = self.speech_view else { return out };
        let at = Vec3::from_array(space::to_physics(view.position));
        let forward = Vec3::from_array(space::to_physics(view.forward)).normalize_or_zero();
        out.player = PlayerFeed {
            position: at.to_array(),
            velocity_dir: match view.velocity.length() > 0.5 {
                true => Vec3::from_array(space::to_physics(view.velocity)).normalize_or_zero().to_array(),
                false => [0.0; 3],
            },
            forward: forward.to_array(),
            road: self.road_speech_id(at, forward),
            car_type: 0,
            car_colour: 0,
            road_forward: self.speech_watch.road_forward.map(|v| v.to_array()),
            brake: self.speech_watch.driving.brake,
            handbrake: self.speech_watch.driving.handbrake,
            up_y: self.speech_watch.driving.up_y,
            // The scene fills in the speech map's area and the player's units.
            speech_map_id: -1,
            metric: false,
        };
        let velocity = Vec3::from_array(space::to_physics(view.velocity));
        let slot_forward = blackbox_pursuit::goals::approach::motion_vector(
            Vec2::new(velocity.x, velocity.z),
            Vec2::new(forward.x, forward.z),
        )
        .normalize_or_zero();
        self.list_cops(&mut out, at, forward, slot_forward);
        out.heli = self.heli_feed(at);
        out
    }

    /// Metres from `camera` (physics space) to the nearest computer racer, `None` without one.
    pub fn nearest_racer(&self, camera: Vec3) -> Option<f32> {
        let racers = self.cars.iter().filter(|car| car.is_racer());
        racers.map(|car| car.physics_position().distance(camera)).min_by(f32::total_cmp)
    }

    /// The speech id of the road nearest to `at` (0 for an unnamed road), `None` off every road.
    pub(super) fn road_speech_id(&self, at: Vec3, heading: Vec3) -> Option<u16> {
        let near = closest_segment(&self.network, &self.index, at, heading, 0.0, SegmentFilter::default())?;
        let road = self.network.segment(near.segment).road?;
        Some(self.network.roads.get(usize::from(road))?.speech_id)
    }

    /// Every cop car of the chase and the roadblock's cars, wrecked ones included for a while.
    fn list_cops(&self, out: &mut SpeechFeed, at: Vec3, forward: Vec3, slot_forward: Vec2) {
        let right = Vec2::new(slot_forward.y, -slot_forward.x);
        let ahead = slot_forward;
        for car in &self.cars {
            let listed = matches!(car.role, Role::Cop(_)) || car.is_roadblock();
            if !listed {
                continue;
            }
            let position = car.physics_position();
            let to_cop = position - at;
            let distance = to_cop.length();
            let sees = !car.is_wrecked()
                && match car.is_roadblock() {
                    true => !self.hidden_from_cars() && distance < blackbox_pursuit::roadblock::standing::SEES_YOU,
                    false => car.sees_player(),
                };
            let offset = self.formation_slot(car.key());
            let slot = offset.map(|offset| Vec2::new(at.x, at.z) + right * offset.x + ahead * offset.y);
            let damage = car.cop_health_sample().map_or(0.0, |s| s.damage);
            out.push_cop(CopFeed {
                id: car.speech_id(),
                active: !car.is_wrecked(),
                destroyed: car.is_wrecked(),
                health: (1.0 - damage).clamp(0.0, 1.0),
                distance,
                speed_mph: car.speed().abs() / super::super::traffic::MPH,
                position: position.to_array(),
                los: sees,
                in_view: sees && distance < IN_VIEW_RANGE,
                ahead: horizontal(to_cop).normalize_or_zero().dot(horizontal(forward).normalize_or_zero()) > 0.0,
                in_formation: slot.is_some(),
                in_position: slot.is_some_and(|aim| Vec2::new(position.x, position.z).distance(aim) <= IN_POSITION),
                offset: offset.map_or([0.0; 2], |offset| offset.to_array()),
                vehicle: crate::audio::radio_tables::vehicle_of(&car.name),
                road: self.road_speech_id(position, car.physics_forward()).unwrap_or(0),
                roadblock: car.is_roadblock(),
            });
        }
        out.roadblock = self.roadblock_feed(out, at);
    }

    /// The roadblock, when its cars stand: the nearest of its cars gives it an identity that holds while it stands.
    fn roadblock_feed(&self, out: &SpeechFeed, at: Vec3) -> Option<RoadblockFeed> {
        if !self.police.roadblock_standing() {
            return None;
        }
        let cars: Vec<&CopFeed> = out.cops().iter().filter(|c| c.roadblock).collect();
        let id = cars.iter().map(|c| c.id).min().unwrap_or(NO_ROADBLOCK + 1);
        let nearest = cars.iter().map(|c| Vec3::from_array(c.position).distance(at)).fold(f32::INFINITY, f32::min);
        Some(RoadblockFeed {
            id,
            visual: cars.iter().any(|c| c.los || c.in_view),
            spike_strips: self.roadblocks.strip_count().min(255) as u8,
            distance: nearest,
        })
    }

    /// The helicopter, while it is in the chase.
    fn heli_feed(&self, at: Vec3) -> Option<HeliFeed> {
        let heli = self.police.heli_view()?;
        Some(HeliFeed {
            id: HELI_ID,
            active: !heli.leaving,
            los: heli.sees,
            distance: heli.position.distance(at),
            fuel_secs: heli.fuel,
        })
    }
}

/// The helicopter as the radio sees it.
pub(super) struct HeliView {
    pub position: Vec3,
    pub sees: bool,
    pub leaving: bool,
    pub fuel: f32,
}

impl Police {
    /// The helicopter's state for the radio, `None` without one.
    pub(super) fn heli_view(&self) -> Option<HeliView> {
        let heli = self.heli.as_ref()?;
        Some(HeliView {
            position: heli.body.position,
            sees: heli.sight.visible(),
            leaving: matches!(heli.mode, blackbox_pursuit::helicopter::Mode::Exit(_)),
            fuel: heli.fuel.max(0.0),
        })
    }
}
