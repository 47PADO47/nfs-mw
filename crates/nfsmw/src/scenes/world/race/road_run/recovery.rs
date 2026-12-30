//! An opt-in backstop for a driver that keeps circling or backing into the same obstruction.
use super::super::road_progress::{equivalent, shared_ends};
use super::*;

pub(super) struct Watch {
    delay: f32,
    best: f32,
    previous: f32,
    moving: f32,
    ticks: f32,
    elapsed: f32,
    wrong_level: f32,
}

impl Watch {
    pub(super) fn new(delay: f32) -> Self {
        Self { delay, best: 0., previous: 0., moving: 0., ticks: 0., elapsed: 0., wrong_level: 0. }
    }
    pub(super) fn tick(&mut self, dt: f32) {
        self.ticks += dt;
    }
    fn check(&mut self, progress: f32, wrong: bool) -> bool {
        // The shared driver only gets to reverse on physics ticks. A slow
        // motion shot or extra rendered frame must not spend that time.
        let dt = std::mem::take(&mut self.ticks);
        if self.delay == 0. || dt <= 0. {
            return false;
        }
        self.moving = match progress - self.previous > 2. * dt {
            true => 0.75,
            false => (self.moving - dt).max(0.),
        };
        self.previous = progress;
        self.wrong_level = match wrong {
            true => self.wrong_level + dt,
            false => 0.,
        };
        if !wrong && progress >= self.best + 20. {
            self.best = progress;
            self.elapsed = 0.;
            return false;
        }
        self.elapsed += dt;
        // The normal driver may already be recovering after a long reverse,
        // even though it has yet to reach its old high point.
        if (!wrong && self.moving > 0.) || (self.elapsed < self.delay && self.wrong_level < self.delay * 0.5) {
            return false;
        }
        self.elapsed = self.delay - 0.5;
        self.wrong_level = 0.;
        true
    }
}

impl Leg {
    pub(super) fn recover(&mut self, scene: &mut WorldScene, s: &RoadState) {
        if s.crossed != 0 || !self.recovery.check(s.progress[1], s.wrong_level & 2 != 0) || s.gap < 110. {
            return;
        }
        let old = space::to_render(self.last[1].to_array());
        if scene.road_car_visible(old) {
            return;
        }
        let Some(t) = scene.traffic.as_mut() else { return };
        let Some(path) = t.racer_mut(SLOT).and_then(|driver| driver.route.clone()) else { return };
        let net = t.road_graph().0;
        // Never skip the obstruction or gain ground, even after backing up.
        let distance = (s.progress[1] - 28.).max(0.);
        let index = self.route.leg_at(distance);
        // Put the driver on its own path, including a shortcut if chosen.
        let main = &self.route.legs[index];
        let Some(leg) = path.legs.get(index) else { return };
        let shared = shared_ends(net, &self.route.steps[main.steps.clone()], &path.steps[leg.steps.clone()]);
        let station = leg.start + equivalent(distance - main.start, main.length, leg.length, shared);
        let Some((near, _)) = path.point_at(net, station) else { return };
        let Some((at, forward)) = t.race_reset_spot(&path, index, &[], near) else { return };
        let target = space::to_render(at.to_array());
        let Some(hit) = path.locate(net, at, index..index + 1) else { return };
        let placed = main.start + equivalent(hit.distance - leg.start, leg.length, main.length, shared);
        if placed > s.progress[1]
            || t.car_census().iter().any(|(_, pos, _, _)| pos.distance(target) < 10.)
            || scene.road_car_visible(target)
            || scene.players.lead().is_none_or(|d| d.position().distance(target) < 110.)
        {
            return;
        }
        let Some(t) = scene.traffic.as_mut() else { return };
        let ground = crate::scenes::world::drive::WorldGround {
            collision: scene.residency.collision(),
            surfaces: &scene.physics.surfaces,
        };
        if !t.place_road_driver(SLOT, at, forward, &ground) {
            return;
        }
        if let Some(trace) = &mut self.trace {
            trace.recovered = true;
        }
        self.index[1] = index;
        self.last[1] = at;
        self.recovery = Watch::new(self.recovery.delay);
        log::info!("open road: recovered driver at {distance:.0} m after no progress");
    }
}

#[cfg(test)]
impl Watch {
    fn step(&mut self, progress: f32, dt: f32, wrong: bool) -> bool {
        self.tick(dt);
        self.check(progress, wrong)
    }
}

#[test]
fn road_run_stall_waits_for_simulation_and_leaves_a_recovering_driver_alone() {
    let mut watch = Watch::new(12.);
    assert!(!watch.step(1726., 0.02, false));
    assert!(!watch.step(1726., 3., false));
    for _ in 0..360 {
        assert!(!watch.check(1726., false));
    }
    assert!(!watch.step(1680., 2., false)); // reverse
    assert!(!watch.step(1683., 6.9, false));
    assert!(!watch.step(1698., 0.2, false)); // gaining ground below the old high point
    assert!(!watch.check(1698., false)); // extra frame at the same position
    assert!(!watch.step(1698., 0.1, false));
    assert!(watch.step(1698., 1., false)); // stuck again
}

#[test]
fn road_run_reverse_and_circling_do_not_reset_the_stall_clock() {
    let mut watch = Watch::new(12.);
    assert!(!watch.step(5795., 0.1, false));
    for d in [5763., 5795., 5700., 5600., 5512.] {
        assert!(!watch.step(d, 2., false));
    }
    assert!(watch.step(5512., 2., false));
    assert!(!watch.step(5817., 0.1, false));
    assert!(!watch.step(5817., 10., false));
    assert!(!watch.step(5700., 1., false));
    assert!(!watch.step(5720., 2., false)); // the shared driver recovered
    assert!(!Watch::new(0.).step(0., 100., true));
    let mut bridge = Watch::new(12.);
    assert!(!bridge.step(5100., 3., true));
    assert!(bridge.step(5350., 3., true));
}
