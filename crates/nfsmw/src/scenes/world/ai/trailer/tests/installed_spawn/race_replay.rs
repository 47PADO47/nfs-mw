//! Drives a recorded field through the live traffic manager, so a race's ambient traffic can be compared with a
//! recording of the original. Spec: `docs/specs/traffic-race-driving.md`.
use std::fmt::Write as _;

use blackbox_roads::{RandomSource, RoadNav};

use super::*;
use crate::scenes::world::ai::{Body, Focus, ModelRequest, TrafficWorld, streams::Streams};
use crate::scenes::world::race::installed_race_traffic;
use crate::settings::TrafficPolicy;
use crate::viewer::camera::Lens;

const SEEDS: u64 = 12;
/// The vehicle budget of the original.
const BUDGET: usize = 20;

/// One tick of the recorded field: the player's car first, then its opponents (physics space).
struct Row {
    time: f32,
    bodies: Vec<Body>,
}

/// Reads `time dt` and `x y z vx vy vz` per car on each line, after a header line.
fn read_path(text: &str) -> Vec<Row> {
    let mut rows = Vec::new();
    for line in text.lines().skip(1) {
        let values: Vec<f32> = line.split_whitespace().map(|v| v.parse().unwrap()).collect();
        // Partial ticks of a pause are no simulated step.
        if values[1] < 0.5 * STEP {
            continue;
        }
        let (cars, remainder) = values[2..].as_chunks::<6>();
        assert!(remainder.is_empty() && !cars.is_empty(), "incomplete recorded field at {}", values[0]);
        let bodies = cars
            .iter()
            .map(|v| {
                let velocity = Vec3::new(v[3], v[4], v[5]);
                Body {
                    position: Vec3::new(v[0], v[1], v[2]),
                    velocity,
                    forward: glam::Vec2::new(v[3], v[5]).try_normalize().unwrap_or(glam::Vec2::Y),
                    half_width: 1.0,
                    half_length: 2.2,
                }
            })
            .collect();
        rows.push(Row { time: values[0], bodies });
    }
    rows
}

fn focus_of(body: Body) -> Focus {
    let at = space::to_render(body.position.to_array());
    let way = space::to_render([body.forward.x, 0.0, body.forward.y]);
    Focus { position: [at.x, at.y], heading: way.y.atan2(way.x), speed: body.velocity.length(), body: Some(body) }
}

/// The view behind the car.
fn lens_of(body: Body) -> Lens {
    let at = space::to_render(body.position.to_array());
    let way = space::to_render([body.forward.x, 0.0, body.forward.y]);
    let eye = at - way * 6.0 + Vec3::Z * 2.0;
    Lens::look_at(eye, eye + way, 60.0, 0.1, 16.0 / 9.0)
}

#[test]
#[ignore = "needs the game (NFSMW_GAME_DIR) and a recorded field (NFSMW_TRAFFIC_PATH, NFSMW_TRAFFIC_RACE)"]
fn installed_traffic_race_replay_of_a_recorded_field() {
    let setting = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let dir = GameDir::open(setting("NFSMW_GAME_DIR")).unwrap();
    let rows = read_path(&std::fs::read_to_string(setting("NFSMW_TRAFFIC_PATH")).unwrap());
    let race = installed_race_traffic(&dir, &setting("NFSMW_TRAFFIC_RACE"));
    let gap = race.start.distance(rows[0].bodies[0].position);
    eprintln!("density {} pattern {:?}; recorded start {gap:.0} m from the race's", race.density, race.pattern);
    assert!(gap < 60.0, "the recorded field is in another race");
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let data = PhysicsData::load(&dir).unwrap();
    let mut collision = blackbox_collision::CollisionWorld::new(index.collision_grid.clone());
    for section in index.sections.iter().filter(|s| s.is_spatial()) {
        let bytes = dir.read_range(&index.stream_file, u64::from(section.file_offset), section.size as usize).unwrap();
        for pack in blackbox_collision::read_collision_packs(&bytes).unwrap() {
            collision.insert(pack);
        }
    }
    let mut renderer = NullBackend::new(Capabilities::baseline("null", GraphicsApi::Vulkan));
    let mut log = String::from("seed t id name seen_speed target x y z vx vy vz blocked dead_end gas brake\n");
    for seed in 0..SEEDS {
        let mut world = TrafficWorld::new(index.road_network.clone().unwrap());
        world.rng = Streams::new(seed);
        world.load_data(data.database(), index.track_zones.clone());
        world.configure(BUDGET, 0);
        world.set_policy(TrafficPolicy::default());
        world.set_event_traffic(race.density, race.pattern.as_deref());
        let route = race.set_roads(&mut world, &index);
        let missed = route.legs.iter().filter(|leg| leg.missing()).count();
        let mut props = PropWorld::default();
        let (mut live, mut peak) = (0, 0);
        for (tick, row) in rows.iter().enumerate() {
            let (lead, field) = row.bodies.split_first().unwrap();
            let (focus, lens) = (focus_of(*lead), lens_of(*lead));
            // The opponents are only cars in the way here: they take no turn in the population.
            world.set_guests(field.iter().map(|&body| (focus_of(body), lens_of(body))));
            world.step(focus, &collision, &mut props, &data.surfaces);
            world.set_guests([]);
            world.finish_step(focus, &lens, &lens, &props, &collision, &data.surfaces);
            for request in world.take_model_requests() {
                let ModelRequest::Traffic(name) = request else { continue };
                let mut car = model(&dir, &data, &name, &mut renderer);
                if let Some(name) = data.trailer_of(&name) {
                    car.trailer = Some(Box::new(model(&dir, &data, &name, &mut renderer)));
                }
                world.models.push(car);
            }
            if world.population_stats.spawned == 0 && tick % 120 == 119 {
                let stats = &world.population_stats;
                eprintln!(
                    "seed {seed} {:.0} s without a car: {} probes, refused {:?}",
                    row.time - rows[0].time,
                    stats.attempts,
                    stats.rejected
                );
            }
            live += world.cars.len();
            peak = peak.max(world.cars.len());
            if tick % 6 != 0 {
                continue;
            }
            for car in &world.cars {
                let (body, controls) = (car.body(), car.controls());
                let (p, v) = (body.position, body.velocity);
                let (wanted, blocked, dead_end) = car.traffic_decision();
                writeln!(
                    log,
                    "{seed} {:.3} {} {} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {:.2} {} {} {:.1} {:.1}",
                    row.time,
                    car.audio_emitter().id,
                    car.name,
                    v.length(),
                    wanted,
                    p.x,
                    p.y,
                    p.z,
                    v.x,
                    v.y,
                    v.z,
                    u8::from(blocked),
                    u8::from(dead_end),
                    controls.gas,
                    controls.brake
                )
                .unwrap();
            }
        }
        let mean = live as f32 / rows.len() as f32;
        let last = focus_of(rows.last().unwrap().bodies[0]);
        eprintln!("seed {seed}: mean {mean:.2} peak {peak}, {missed} leg(s) without a road; {}", world.status(last));
        assert!(peak > 0, "a race with traffic must meet some");
        assert!(world.population_slots(last) <= BUDGET);
    }
    if let Some(out) = std::env::var_os("NFSMW_TRAFFIC_OUT") {
        std::fs::write(out, log).unwrap();
    }
}

/// Force each possible result of the production lane draw, one at a time.
struct DrawLane(f32);

impl RandomSource for DrawLane {
    fn next_f32(&mut self) -> f32 {
        self.0
    }
}

/// Each line of the recording: the time, then the position and the velocity of a car just placed, then the player's.
#[test]
#[ignore = "needs the game (NFSMW_GAME_DIR) and recorded placements (NFSMW_TRAFFIC_SPOTS, NFSMW_TRAFFIC_RACE)"]
fn installed_traffic_race_replay_accepts_the_recorded_placements() {
    let setting = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("set {name}"));
    let dir = GameDir::open(setting("NFSMW_GAME_DIR")).unwrap();
    let race = installed_race_traffic(&dir, &setting("NFSMW_TRAFFIC_RACE"));
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let mut world = TrafficWorld::new(index.road_network.clone().unwrap());
    race.set_roads(&mut world, &index);
    let mut refused = Vec::new();
    let mut checked = 0;
    for line in std::fs::read_to_string(setting("NFSMW_TRAFFIC_SPOTS")).unwrap().lines() {
        let v: Vec<f32> = line.split_whitespace().map(|v| v.parse().unwrap()).collect();
        checked += 1;
        let (at, way) = (Vec3::new(v[1], v[2], v[3]), Vec3::new(v[4], 0.0, v[6]).normalize());
        // The logged position is after lane selection. A connector often overlaps
        // the end of the actual spawn lane and can win a second nearest-road search.
        let mut nearest = f32::INFINITY;
        for segment in world.index.near(at, blackbox_roads::SEARCH_RADIUS) {
            if !world.on_race_roads(segment) {
                continue;
            }
            for node in 0..=1 {
                let count = RoadNav::spawn_lanes(&world.network, segment, node).len();
                for lane in 0..count {
                    let mut draw = DrawLane((lane as f32 + 0.5) / count as f32);
                    let mut nav = RoadNav::traffic();
                    nav.segment = segment;
                    nav.node_ind = node;
                    assert!(nav.can_traffic_spawn(&world.network, &mut draw));
                    let line = nav.lane_line();
                    let t = line.closest_t(at, world.network.segment(segment).length);
                    let delta = line.position(t) - at;
                    let tangent = line.tangent(t).with_y(0.0).normalize_or_zero();
                    if delta.y.abs() <= 4.0 && tangent.dot(way) >= 0.95 {
                        nearest = nearest.min(delta.x.hypot(delta.z));
                    }
                }
            }
        }
        eprintln!("{:.3} s: nearest eligible race lane {nearest:.3} m away", v[0]);
        if nearest > 0.75 {
            refused.push(v[0]);
        }
    }
    assert!(checked > 0, "no recorded placements");
    assert!(refused.is_empty(), "the original placed cars here: {refused:?}");
}
