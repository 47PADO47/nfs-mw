//! Keep a road driver alive while any driving view could still show the car.
use super::*;
use crate::viewer::camera::{Camera, Lens, RearView};
use blackbox_scene::{Aabb, Frustum};

fn visible(lens: &Lens, at: Vec3) -> bool {
    let r = Vec3::splat(5.);
    Frustum::from_view_proj(&lens.view_proj()).intersects(&Aabb { min: at - r, max: at + r })
}

#[derive(Default)]
pub(in crate::scenes::world::race) struct Departure {
    tail: Option<Box<Leg>>,
    hidden: f32,
    next_turn: f32,
}

impl Departure {
    fn forgotten(&mut self, dt: f32, gap: f32, seen: bool) -> bool {
        if seen || gap < 260. {
            self.hidden = 0.;
            return false;
        }
        self.hidden += dt;
        self.hidden >= 1.5
    }
}

impl WorldScene {
    pub(super) fn road_car_visible(&self, at: Vec3) -> bool {
        let aspect = self.drawn_aspect.max(self.physics_aspect).max(16. / 9.);
        if visible(&self.gameplay_lens(aspect), at) || visible(&self.simulation_lens(aspect), at) {
            return true;
        }
        if !self.tuning.rear_view_mirror {
            return false;
        }
        let Some(car) = self.players.lead() else { return true };
        let pose = car.pose();
        let mirror = RearView { position: pose.position, rotation: pose.rotation }.lens(5.);
        self.detail.mirror_far.is_none_or(|far| mirror.position.distance(at) < far + 8.) && visible(&mirror, at)
    }

    pub(super) fn put_driver(&mut self, cmd: &RoadOrder, wait: f32, rating: &mut f32) -> Option<bool> {
        let model = cmd.car.text()?;
        let key = crate::scenes::world::racer_appearance::road_key(model, cmd.style);
        let start = pose(self)?;
        let drive = self.players.lead()?;
        let traffic = self.traffic.as_mut()?;
        match traffic.racer_model_state(&key) {
            ModelState::Pending => {
                traffic.request_racer_model(&key);
                return Some(false);
            }
            ModelState::Failed => return None,
            ModelState::Loaded => {}
        }
        let traffic = self.traffic.as_ref()?;
        let offsets = [cmd.offset, cmd.offset.signum() * 105., cmd.offset.signum() * 162., -80., -155., -230., -290.];
        let count = match (cmd.offset > 0., wait < 3.) {
            (true, true) => 3,
            _ => offsets.len(),
        };
        let mut chosen = None;
        for offset in &offsets[..count] {
            let Some(spot) = along(traffic, start, *offset, 0) else { continue };
            let dir = space::to_render(spot.forward.to_array());
            let spawn = Spawn { position: space::to_render(spot.position.to_array()), heading: dir.y.atan2(dir.x) };
            if spot.position.distance(start.position) < 12.
                || spot.forward.dot(start.forward) < 0.3
                || traffic.car_census().iter().any(|(_, pos, _, _)| pos.distance(spawn.position) < 9.)
                || self.road_car_visible(spawn.position)
            {
                continue;
            }
            chosen = Some(spawn);
            break;
        }
        let Some(spawn) = chosen else { return Some(false) };
        let (physics, bias) = match cmd.performance > 0. {
            true => {
                let car = super::super::load::race_hardware(&self.physics, model, drive.performance.junkman).ok()?;
                let ratings = nfsmw_data::car::physics::ratings::RatingBook::load(&self.dir)
                    .ok()
                    .and_then(|book| book.for_car(&drive.car_name))
                    .map_or([1.; 3], |e| e.rating(drive.performance));
                // A fixed exotic-car floor would override most of a starter car's ratings.
                // Keep the career calculation but limit how far it can lift the weakest axis.
                *rating = ratings[0];
                let lowest = ratings.into_iter().fold(1_f32, f32::min);
                let floor = cmd.performance.min(lowest + 0.035);
                (Some(car), super::super::load::matching_weights(floor, ratings))
            }
            false => (None, [0.3; 3]),
        };
        let spec = RacerSpawn {
            id: SLOT,
            model: key,
            physics,
            spawn,
            ai: nfsmw_data::pursuit::ai_vehicle(self.physics.database(), model),
            player: drive.ai_performance(),
            player_nitrous: drive.nitrous_hardware(),
            bias,
            base_skill: cmd.skill,
            speed: cmd.speed,
            held: false,
            person: None,
        };
        self.traffic.as_mut()?.spawn_racer(&spec, self.residency.collision(), &self.physics.surfaces).then_some(true)
    }

    pub(super) fn send_driver_away(&mut self, leg: Option<Leg>) {
        if let Some(racer) = self.traffic.as_mut().and_then(|t| t.racer_mut(SLOT)) {
            racer.set_catch_up(0., 0.);
        }
        let tail = leg.filter(Leg::pending_finish).map(Box::new);
        if !tail.as_deref().is_some_and(Leg::opponent_racing) {
            self.turn_away();
        }
        self.race_mods.departure = Some(Departure { tail, ..Default::default() });
    }

    fn turn_away(&mut self) {
        let Some(t) = self.traffic.as_mut() else { return };
        let Some(i) = t.racer_car_index(SLOT) else { return };
        t.set_nis_lights(i, None);
        if let Some(driver) = t.racer_mut(SLOT) {
            driver.route = None;
            driver.set_leg(None);
            driver.set_goal(None);
            driver.set_cruise_speed(44.);
        }
    }

    pub(super) fn leaving(&mut self, dt: f32) -> bool {
        let Some(mut exit) = self.race_mods.departure.take() else {
            return false;
        };
        let Some(t) = self.traffic.as_ref() else { return false };
        let Some((_, at, _)) = t.racers().find(|r| r.0 == SLOT) else { return false };
        if let Some(leg) = exit.tail.as_deref_mut() {
            let racing = leg.opponent_racing();
            let mut state = RoadState { dt, ..Default::default() };
            let valid = pose(self).and_then(|p| leg.observe(self, &mut state, [p.position, at])).is_some();
            if racing {
                if valid && leg.opponent_racing() && leg.steer(self).is_some() {
                    self.race_mods.departure = Some(exit);
                    return true;
                }
                self.turn_away();
            }
            if !valid || !leg.pending_finish() {
                exit.tail = None;
            }
        }
        let Some(t) = self.traffic.as_ref() else { return false };
        let pos = space::to_render(at.to_array());
        let gap = self.players.lead().map_or(0., |p| p.position().distance(pos));
        if exit.forgotten(dt, gap, self.road_car_visible(pos)) {
            if let Some(t) = self.traffic.as_mut() {
                t.remove_racer(SLOT);
            }
            return false;
        }
        exit.next_turn -= dt;
        if exit.next_turn <= 0.
            && let Some([x, y]) = t.racer_heading(SLOT)
        {
            let start = Goal { position: at, forward: Vec3::new(-y, 0., x) };
            let (net, index) = t.road_graph();
            let open = SegmentFilter { open: true, ..Default::default() };
            let mut cursor = RoadNav::new(NavKind::Direction, LaneType::Racing, open);
            if cursor.init_at_point(net, index, at, start.forward, true) {
                // Favour a side street at the next fork, on the side away from the player.
                let side = start.forward.cross(Vec3::Y);
                let sign = match pose(self) {
                    Some(p) if side.dot(p.position - at) > 0. => -1.,
                    _ => 1.,
                };
                cursor.advance(net, 700., start.forward * 0.42 + side * sign, &mut SplitMix(0));
                if !cursor.dead_end
                    && cursor.position.distance(at) > 150.
                    && let Some(r) = self.traffic.as_mut().and_then(|t| t.racer_mut(SLOT))
                {
                    r.set_goal(Some(cursor.position));
                }
            }
            exit.next_turn = 5.;
        }
        self.race_mods.departure = Some(exit);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn road_run_mirror_and_look_back_keep_a_departing_car() {
        let mirror = RearView { position: Vec3::ZERO, rotation: glam::Quat::IDENTITY }.lens(3.5);
        let behind = -Vec3::X * 320.;
        assert!(visible(&mirror, behind));
        assert!(!visible(&mirror, -behind));
        let mut leave = Departure::default();
        assert!(!leave.forgotten(3., 320., visible(&mirror, behind)));
        assert!(!leave.forgotten(2., 200., false));
        assert!(!leave.forgotten(1., 300., false));
        assert!(!leave.forgotten(1., 300., true));
        assert!(!leave.forgotten(1., 300., false));
        assert!(leave.forgotten(0.6, 300., false));
    }
}
