//! Queue regression using synthetic VehicleSpec::example with Reference tire integration.
//! The player is an avoidable without collision response: attempted overlap must fail first.
//! These inputs do not establish complete original-game route or following-gap parity.

use super::*;
use blackbox_vehicle::tires::TireIntegration;

const WAIT_STEPS: u32 = 20 * 60;
const SETTLED_STEPS: u32 = 5 * 60;
const CLEAR_STEPS: u32 = 3 * 60;

struct QueueRig {
    car: AiCar,
    net: RoadNetwork,
    index: SegmentIndex,
    collision: CollisionWorld,
    surfaces: SurfaceTable,
    props: PropWorld,
    rng: SplitMix,
}

impl QueueRig {
    fn new(patrol: bool) -> Self {
        let (car, net, collision, surfaces) = fixture_with_tires(patrol, 10.0, TireIntegration::Reference);
        let index = SegmentIndex::build(&net);
        Self { car, net, index, collision, surfaces, props: PropWorld::default(), rng: SplitMix(42) }
    }

    fn tick(&mut self, player: Option<Body>) {
        self.tick_with_traffic(player, &[(self.car.body(), false)]);
    }

    fn tick_with_traffic(&mut self, player: Option<Body>, bodies: &[(Body, bool)]) {
        let mut ctx = Ctx {
            net: &self.net,
            index: &self.index,
            rng: &mut self.rng,
            bodies,
            radii: &[],
            me: 0,
            player,
            aims: &[],
            slotted: &[],
            lights: None,
        };
        self.car.step(&mut ctx, &self.collision, &mut self.props, &self.surfaces);
    }

    fn finite_pose(&self) -> bool {
        let body = self.car.body();
        body.position.is_finite() && body.velocity.is_finite() && self.car.sim.pose().rotation.is_finite()
    }

    fn state(&self) -> String {
        let body = self.car.body();
        let facing = glam::Vec2::new(self.car.target.x - body.position.x, self.car.target.z - body.position.z)
            .try_normalize()
            .map_or(0.0, |toward| body.forward.dot(toward));
        format!(
            "position={:?} velocity={:?} wanted={} blocked={} facing={} gas={} brake={} steer={} handbrake={} target={:?}",
            body.position,
            body.velocity,
            self.car.speed,
            self.car.blocked,
            facing,
            self.car.controls.gas,
            self.car.controls.brake,
            self.car.controls.steer,
            self.car.controls.handbrake,
            self.car.target,
        )
    }
}

/// A positive result means separated on at least one rectangle axis; otherwise the bodies overlap.
pub(super) fn planar_separation(me: &Body, player: &Body) -> f32 {
    let right = |forward: glam::Vec2| glam::Vec2::new(forward.y, -forward.x);
    let delta = glam::Vec2::new(player.position.x - me.position.x, player.position.z - me.position.z);
    let extent = |body: &Body, axis: glam::Vec2| {
        body.forward.dot(axis).abs() * body.half_length + right(body.forward).dot(axis).abs() * body.half_width
    };
    [me.forward, right(me.forward), player.forward, right(player.forward)]
        .into_iter()
        .map(|axis| delta.dot(axis).abs() - extent(me, axis) - extent(player, axis))
        .fold(f32::NEG_INFINITY, f32::max)
}

fn queue_case(distance: f32, lateral_offset: f32) {
    let mut rig = QueueRig::new(false);
    let mut player = rig.car.body();
    player.position += Vec3::new(lateral_offset, 0.0, distance);
    player.velocity = Vec3::ZERO;
    player.forward = -player.forward;
    assert!(planar_separation(&rig.car.body(), &player) > 0.0, "fixture starts without contact");
    let mut saw_braking = false;
    let mut reached_stop = false;
    let mut settled_position = rig.car.body().position;
    for tick in 1..=WAIT_STEPS {
        rig.tick(Some(player));
        let body = rig.car.body();
        assert!(rig.finite_pose(), "distance={distance}, lateral={lateral_offset}, tick={tick}: {}", rig.state());
        assert!(
            planar_separation(&body, &player) > 0.0,
            "attempted overlap: distance={distance}, lateral={lateral_offset}, tick={tick}: {}",
            rig.state()
        );
        saw_braking |= rig.car.controls.brake > 0.5;
        reached_stop |= body.velocity.length() < 0.25;
        if tick == WAIT_STEPS - SETTLED_STEPS {
            settled_position = body.position;
        }
        if tick > WAIT_STEPS - SETTLED_STEPS {
            assert!(
                body.velocity.length() < 0.25 && body.position.distance(settled_position) < 0.05,
                "queue did not stay stopped: distance={distance}, lateral={lateral_offset}, tick={tick}: {}",
                rig.state()
            );
        }
    }
    assert!(
        saw_braking && reached_stop,
        "no braking stop: distance={distance}, lateral={lateral_offset}: {}",
        rig.state()
    );
    let clear_start = rig.car.body().position;
    for tick in 1..=CLEAR_STEPS {
        rig.tick(None);
        assert!(rig.finite_pose(), "clear road, tick={tick}: {}", rig.state());
    }
    assert!(!rig.car.blocked, "the road is clear again: {}", rig.state());
    assert!(
        rig.car.controls.brake > 0.5 && rig.car.body().position.distance(clear_start) < 0.05,
        "the original's stopped car stays until it is removed: distance={distance}, lateral={lateral_offset}: {}",
        rig.state()
    );
}

#[test]
fn traffic_parity_reference_queue_holds_and_stays_when_player_leaves() {
    for (distance, lateral) in [(14.0, 0.0), (14.0, 0.5), (30.0, 0.0), (30.0, 0.5)] {
        queue_case(distance, lateral);
    }
}

#[test]
fn traffic_parity_patrol_uses_police_feedback_and_decision_clock() {
    use blackbox_driver::ControllerKind;

    for (patrol, kind, period) in [(true, ControllerKind::Pid, 8), (false, ControllerKind::Simple, 10)] {
        let mut rig = QueueRig::new(patrol);
        assert_eq!(rig.car.driver.kind(), kind, "patrol={patrol}");
        rig.car.has_thought = false;
        rig.car.steps = 0;
        for tick in 0..=2 * period {
            rig.tick(None);
            assert_eq!(rig.car.think_elapsed == 0.0, tick % period == 0, "patrol={patrol}, tick={tick}");
            assert!((rig.car.think_delta - period as f32 * STEP).abs() < 1e-5);
        }
    }
}

#[test]
fn traffic_parity_stops_for_a_broadside_police_car_in_the_lane() {
    for offset in [-1.5, 0.0, 1.5] {
        let mut rig = QueueRig::new(false);
        let mut cop = rig.car.body();
        cop.position += Vec3::new(offset, 0.0, 28.0);
        cop.forward = glam::Vec2::X;
        cop.velocity = Vec3::ZERO;
        let mut braked = false;
        for tick in 0..SETTLED_STEPS {
            let cars = [(rig.car.body(), false), (cop, true)];
            rig.tick_with_traffic(None, &cars);
            braked |= rig.car.blocked && rig.car.controls.brake > 0.5;
            assert!(planar_separation(&rig.car.body(), &cop) > 0.0, "offset={offset} tick={tick}: {}", rig.state());
        }
        assert!(braked && rig.car.body().velocity.length() < 0.25, "offset={offset}: {}", rig.state());
    }
}
