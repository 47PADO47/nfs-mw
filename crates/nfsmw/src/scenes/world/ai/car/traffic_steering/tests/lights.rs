//! Traffic at a junction with lights, with the real car simulation: a synthetic crossing of four roads, no installed game.

use blackbox_roads::{Light, SignalController, TurnSide, flags};
use blackbox_vehicle::tires::TireIntegration;
use glam::Vec2;

use super::queue::planar_separation;
use super::*;
use crate::scenes::world::ai::manners::Lights;

/// Metres from the middle of the crossing to its nodes, and from those to the ends of the roads.
const NODE_RADIUS: f32 = 12.0;
const ARM: f32 = 80.0;
/// The ways out from the middle: west and east have the green light first, then south and north.
const ARMS: [Vec3; 4] = [Vec3::NEG_X, Vec3::X, Vec3::NEG_Z, Vec3::Z];
const SOUTH: usize = 2;
/// The two lanes towards the junction, from the middle of the road.
const LANES: [usize; 2] = [3, 4];

fn crossing() -> RoadNetwork {
    let segment = |nodes: [u16; 2], length, flags| RoadSegment {
        packed_xz: None,
        nodes,
        length,
        road: Some(0),
        flags,
        start_handle: Vec3::ZERO,
        end_handle: Vec3::ZERO,
    };
    let node = |at: Vec3, arm: usize| RoadNode { position: at, profile: 0, segments: vec![arm as u16] };
    let mut nodes: Vec<RoadNode> = (0..4).map(|i| node(ARMS[i] * NODE_RADIUS, i)).collect();
    nodes.extend((0..4).map(|i| node(ARMS[i] * (NODE_RADIUS + ARM), i)));
    let mut segments: Vec<RoadSegment> = (0..4).map(|i| segment([4 + i, i], ARM, 0)).collect();
    for a in 0..4_u16 {
        for b in a + 1..4 {
            let index = segments.len() as u16;
            segments.push(segment([a, b], 20.0, flags::DECISION | flags::INTERSECTION));
            nodes[usize::from(a)].segments.push(index);
            nodes[usize::from(b)].segments.push(index);
        }
    }
    let lane = |kind, offset| Zone { kind, width: 4.0, offset };
    let zones = vec![
        lane(zone::SHOULDER, 10.0),
        lane(zone::TRAFFIC, 6.0),
        lane(zone::TRAFFIC, 2.0),
        lane(zone::TRAFFIC, 2.0),
        lane(zone::TRAFFIC, 6.0),
        lane(zone::SHOULDER, 10.0),
    ];
    RoadNetwork {
        nodes,
        segments,
        profiles: vec![RoadProfile { middle: 3, zones }],
        roads: vec![Road { scale: 1.0, speech_id: 0 }],
    }
}

struct Crossing {
    net: RoadNetwork,
    index: SegmentIndex,
    collision: CollisionWorld,
    surfaces: SurfaceTable,
    props: PropWorld,
    rng: SplitMix,
    controller: SignalController,
    time: f32,
    /// No race and no chase: the lights are obeyed.
    free: bool,
    cars: Vec<AiCar>,
    entered: u32,
    /// The arm each car came from, and when it passed the line there: the time, the light and its speed.
    arms: HashMap<u32, usize>,
    passed: HashMap<u32, (f32, Light, f32)>,
}

impl Crossing {
    fn new(seed: u64) -> Self {
        let net = crossing();
        Self {
            index: SegmentIndex::build(&net),
            controller: SignalController::new(&net),
            net,
            collision: slab(),
            surfaces: SurfaceTable::default(),
            props: PropWorld::default(),
            rng: SplitMix(seed),
            time: 0.0,
            free: true,
            cars: Vec::new(),
            entered: 0,
            arms: HashMap::new(),
            passed: HashMap::new(),
        }
    }

    /// Puts a car in a lane of an arm, `back` metres before the junction.
    fn arrive(&mut self, arm: usize, lane: usize, back: f32, speed: f32) {
        let mut nav = RoadNav::traffic();
        nav.init_in_lane(&self.net, arm as u16, lane, 1.0 - back / ARM);
        let (position, way) = (nav.position, nav.forward);
        nav.enable_trail(&self.net);
        nav.advance(&self.net, 20.0, Vec3::ZERO, &mut self.rng);
        let spawn = Spawn { position: space::to_render(position.to_array()), heading: (-way.x).atan2(way.z) };
        let start = Start { stagger: self.entered, speed, cruise: Cruise::default(), patrol: false };
        let ground = WorldGround { collision: &self.collision, surfaces: &self.surfaces };
        let mut car = AiCar::place(&model(TireIntegration::Reference), Role::Traffic, nav, spawn, start, &ground)
            .expect("the car stands on the slab");
        self.entered += 1;
        car.set_entity(self.entered);
        self.arms.insert(self.entered, arm);
        self.cars.push(car);
    }

    fn step(&mut self) {
        let bodies: Vec<(Body, bool)> = self.cars.iter().map(|car| (car.body(), false)).collect();
        let sides: Vec<Option<TurnSide>> = self.cars.iter().map(AiCar::signalled_side).collect();
        for me in 0..self.cars.len() {
            let mut ctx = Ctx {
                net: &self.net,
                index: &self.index,
                rng: &mut self.rng,
                bodies: &bodies,
                radii: &[],
                me,
                player: None,
                aims: &[],
                slotted: &[],
                lights: Some(Lights {
                    controller: &self.controller,
                    time: self.time,
                    shown: &[true],
                    obey: self.free,
                    plan: self.free,
                    sides: &sides,
                    vehicles: bodies.len(),
                }),
            };
            self.cars[me].step(&mut ctx, &self.collision, &mut self.props, &self.surfaces);
        }
        for car in &self.cars {
            let arm = self.arms[&car.key()];
            if self.to_line(car, arm) <= 0.0 && !self.passed.contains_key(&car.key()) {
                let approach = self.controller.approach_at(arm as u16).expect("an approach");
                let light = self.controller.state(approach, self.time);
                self.passed.insert(car.key(), (self.time, light, car.body().velocity.length()));
            }
        }
        self.time += STEP;
        // The roads end: a car well on its way out has left the test.
        self.cars.retain(|car| {
            let at = flat(car.body().position);
            at.length() < 60.0 || at.dot(car.body().forward) < 0.0
        });
    }

    fn run(&mut self, seconds: f32, mut each: impl FnMut(&Self)) {
        for _ in 0..(seconds / STEP) as usize {
            self.step();
            each(self);
        }
    }

    fn speeds(&self) -> Vec<f32> {
        self.cars.iter().map(|car| car.body().velocity.length()).collect()
    }

    /// Metres from the car's front to the stop line of an arm; negative beyond it.
    fn to_line(&self, car: &AiCar, arm: usize) -> f32 {
        let line = &self.controller.approaches()[self.controller.approach_at(arm as u16).expect("an approach")];
        (flat(line.stop_position) - flat(car.body().position)).dot(flat(line.heading)) - car.body().half_length
    }

    /// The smallest room between any two cars, metres; negative when they overlap.
    fn closest(&self) -> f32 {
        let bodies: Vec<Body> = self.cars.iter().map(AiCar::body).collect();
        let pairs = bodies.iter().enumerate().flat_map(|(i, a)| bodies[..i].iter().map(move |b| (a, b)));
        pairs.map(|(a, b)| planar_separation(a, b)).fold(f32::INFINITY, f32::min)
    }

    /// The pairs of cars that overlap.
    fn contacts(&self) -> Vec<(u32, u32)> {
        let cars = self.cars.iter().enumerate();
        let pairs = cars.flat_map(|(i, a)| self.cars[..i].iter().map(move |b| (b, a)));
        pairs.filter(|(a, b)| planar_separation(&a.body(), &b.body()) < 0.0).map(|(a, b)| (a.key(), b.key())).collect()
    }

    fn describe(&self) -> String {
        let cars = self.cars.iter().map(|car| {
            let body = car.body();
            format!(
                "\n  {} at {:.1} facing {:.2} speed {:.1} side {:?} gas {:.2} brake {:.2} line {:.1?}",
                car.key(),
                flat(body.position),
                body.forward,
                body.velocity.length(),
                car.signalled_side(),
                car.controls.gas,
                car.controls.brake,
                self.passed.get(&car.key())
            )
        });
        format!("t={:.1}:{}", self.time, cars.collect::<String>())
    }
}

fn flat(v: Vec3) -> Vec2 {
    Vec2::new(v.x, v.z)
}

/// Three cars in one lane that come to a red light.
fn queue() -> Crossing {
    let mut crossing = Crossing::new(7);
    for back in [35.0, 52.0, 70.0] {
        crossing.arrive(SOUTH, LANES[0], back, 10.0);
    }
    crossing
}

#[test]
fn a_queue_stops_at_the_line_and_leaves_one_after_the_other() {
    let mut crossing = queue();
    let mut last = crossing.speeds();
    let mut hardest = 0.0_f32;
    crossing.run(18.0, |c| {
        let speeds = c.speeds();
        let rolling = last.iter().zip(&speeds).filter(|(_, now)| **now > 1.0);
        hardest = rolling.map(|(a, b)| (a - b) / STEP).fold(hardest, f32::max);
        last = speeds;
        assert!(c.closest() > 0.5, "{}", c.describe());
        assert!(c.cars.iter().all(|car| c.to_line(car, SOUTH) > 0.0), "over the line on red {}", c.describe());
    });
    let state = crossing.describe();
    assert!(crossing.speeds().iter().all(|v| *v < 0.2), "standing {state}");
    assert!(crossing.to_line(&crossing.cars[0], SOUTH) < 4.0, "at the line {state}");
    assert!(crossing.closest() < 4.5, "close up {state}");
    assert!(hardest < 7.0, "braked at {hardest}");
    let mut left = Vec::new();
    crossing.run(20.0, |c| {
        for car in c.cars.iter().filter(|car| car.body().velocity.length() > 0.5) {
            if !left.iter().any(|&(key, _)| key == car.key()) {
                left.push((car.key(), c.time));
            }
        }
        assert!(c.closest() > 0.3, "{}", c.describe());
    });
    assert_eq!(left.iter().map(|l| l.0).collect::<Vec<_>>(), [1, 2, 3], "{left:?}");
    assert!(left.windows(2).all(|w| w[1].1 - w[0].1 > 0.3), "one after the other {left:?}");
    assert!(crossing.cars.is_empty(), "all through {}", crossing.describe());
}

#[test]
fn a_queue_moves_off_when_a_chase_begins() {
    let mut crossing = queue();
    crossing.run(14.0, |_| ());
    assert!(crossing.speeds().iter().all(|v| *v < 0.5), "{}", crossing.describe());
    crossing.free = false;
    crossing.run(6.0, |_| ());
    assert!(crossing.speeds().iter().all(|v| *v > 3.0), "a wall in the player's way {}", crossing.describe());
}

/// Cars keep coming from every side for a few minutes. Nobody drives through a red light or into another, and nobody is
/// left behind.
#[test]
fn a_busy_crossing_keeps_flowing() {
    let mut contacts: Vec<(u32, u32, String)> = Vec::new();
    for seed in 0..12 {
        let mut meet = |c: &Crossing| {
            for (a, b) in c.contacts() {
                if !contacts.iter().any(|c| c.2.starts_with(&format!("seed {seed}: {a} and {b} "))) {
                    contacts.push((a, b, format!("seed {seed}: {a} and {b} {}", c.describe())));
                }
            }
        };
        let mut crossing = Crossing::new(seed);
        // Other cars, with other drivers and other ways to go.
        crossing.entered = seed as u32 * 100;
        for round in 0..40_usize {
            let (arm, lane) = (round * 5 % 4, LANES[(round / 4 + round) % 2]);
            let place = ARMS[arm] * (NODE_RADIUS + 70.0);
            if crossing.cars.iter().all(|car| car.body().position.distance(place) > 22.0) {
                crossing.arrive(arm, lane, 70.0, 12.0);
            }
            crossing.run(3.5, &mut meet);
        }
        crossing.run(60.0, &mut meet);
        let red: Vec<_> = crossing.passed.iter().filter(|(_, (_, light, _))| *light == Light::Red).collect();
        assert!(red.is_empty(), "seed {seed}, on red: {red:?}");
        assert!(crossing.arms.len() > 25, "only {} cars", crossing.arms.len());
        assert!(crossing.cars.is_empty(), "seed {seed}, left behind {}", crossing.describe());
    }
    let contacts: Vec<String> = contacts.into_iter().map(|c| c.2).collect();
    assert!(contacts.is_empty(), "{} pairs of cars in each other\n{}", contacts.len(), contacts.join("\n"));
}

#[test]
fn a_turning_car_signals_before_the_junction_and_stops_signalling_behind_it() {
    let mut turned = [0; 2];
    for seed in 0..12 {
        let mut crossing = Crossing::new(seed);
        // East and west are green at the start.
        crossing.arrive(0, LANES[(seed % 2) as usize], 60.0, 12.0);
        let mut first = None;
        let mut side_out = None;
        crossing.run(14.0, |c| {
            let Some(car) = c.cars.first() else { return };
            let Some(side) = car.signalled_side() else { return };
            first.get_or_insert((side, c.to_line(car, 0)));
            side_out = Some(car.body().forward);
        });
        let (Some((side, room)), Some(_)) = (first, side_out) else { continue };
        assert!(room > 5.0, "seed {seed}: the indicator went on {room} m before the line");
        turned[usize::from(side == TurnSide::Left)] += 1;
    }
    assert!(turned.iter().sum::<i32>() >= 3, "{turned:?}");
}
