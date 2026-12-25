//! Following the road from Rockport to Palmont over the collision of both games. Needs the installs: set `NFSMW_GAME_DIR` and
//! `NFSC_GAME_DIR`.

use std::collections::{HashMap, VecDeque};

use blackbox_collision::{CollisionWorld, RayOptions};
use blackbox_roads::RoadNetwork;
use glam::Vec3;

use super::place::to_physics;
use super::{CarbonCity, open_install};
use crate::world::section::load_collision;
use crate::world::{DEFAULT_TRACK, WorldIndex};

/// On the highway north of the exit, and on Palmont's street past the end of the bridge.
const FROM: [f32; 3] = [-558.0, 2790.0, 220.0];
const TO: [f32; 3] = [-3900.0, 1381.0, 80.0];
const STEP: f32 = 2.0;
/// The wall of the bridge begins at this x, and the exit ends at this y, on the canyon road.
const BRIDGE_FROM: f32 = -1808.0;
const EXIT_TO: f32 = 1868.0;
/// How far to each side it is looked where a car can get.
const OUT: f32 = 30.0;
/// How far to the right of the middle of the road each run goes.
const LANES: [f32; 3] = [-3.5, 0.0, 3.5];

/// How far ahead and back along the road, in places, its floor has to be loaded, and how often that is looked at.
const AHEAD: usize = 75;
const LOOK: usize = 10;

/// The places along the shortest chain of segments between two nodes.
fn way(net: &RoadNetwork, from: u16, to: u16) -> Vec<Vec3> {
    let mut came: HashMap<u16, (u16, u16)> = HashMap::from([(from, (from, 0))]);
    let mut waiting = VecDeque::from([from]);
    while let Some(node) = waiting.pop_front() {
        for &s in &net.node(node).segments {
            let Some(next) = net.segment(s).other_node(node) else { continue };
            if let std::collections::hash_map::Entry::Vacant(new) = came.entry(next) {
                new.insert((node, s));
                waiting.push_back(next);
            }
        }
    }
    let mut parts = Vec::new();
    let mut node = to;
    while node != from {
        let (before, s) = came[&node];
        let segment = net.segment(s);
        let [a, d] = segment.nodes.map(|n| net.node(n).position);
        let (b, c) = match segment.is_curved() {
            true => (a + segment.start_handle, d + segment.end_handle),
            false => (a.lerp(d, 1.0 / 3.0), a.lerp(d, 2.0 / 3.0)),
        };
        let count = (segment.length / STEP).ceil().max(1.0) as usize;
        let mut part: Vec<Vec3> = (0..count)
            .map(|i| {
                let t = i as f32 / count as f32;
                let u = 1.0 - t;
                a * u * u * u + b * 3.0 * u * u * t + c * 3.0 * u * t * t + d * t * t * t
            })
            .collect();
        if segment.nodes[0] != before {
            part.reverse();
        }
        parts.push(part);
        node = before;
    }
    parts.into_iter().rev().flatten().collect()
}

#[test]
#[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
fn the_road_from_rockport_to_palmont_has_a_floor_and_nothing_across_it() {
    let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let Some(carbon) = open_install(None).unwrap() else { return };
    let dir = game_install::GameDir::open(path).unwrap();
    let mut index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let rockport = index.sections.len();
    let sections = index.join(CarbonCity::load(&carbon).unwrap()).unwrap();
    let net = index.road_network.as_ref().unwrap();
    let node = |p: [f32; 3]| {
        let place = Vec3::from_array(to_physics(p));
        let distance = |i: &usize| net.nodes[*i].position.distance(place);
        (0..net.nodes.len()).min_by(|a, b| distance(a).total_cmp(&distance(b))).unwrap() as u16
    };
    let way = way(net, node(FROM), node(TO));
    let mut world = CollisionWorld::new(index.collision_grid.take());
    let mut file = std::fs::File::open(dir.resolve(&index.stream_file).unwrap()).unwrap();
    let mut owners = HashMap::new();
    for (i, section) in index.sections.iter().enumerate() {
        let packs = match i < rockport {
            true => {
                let mut packs = load_collision(&mut file, section).unwrap();
                sections.clear_collision(&mut packs);
                packs
            }
            false => sections.collision(i).unwrap(),
        };
        for pack in packs {
            owners.insert(pack.section, section.number);
            world.insert(pack);
        }
    }
    let faces = RayOptions { barriers: false, skip_groups: true, ..RayOptions::default() };
    let walls = RayOptions { faces: false, skip_groups: true, ..RayOptions::default() };
    let up = |p: Vec3, by: f32| (p + Vec3::Y * by).to_array();
    let (mut holes, mut blocked, mut steps, mut last) = (Vec::new(), Vec::new(), Vec::new(), None::<Vec3>);
    let mut floors = Vec::new();
    // The game puts a car back that is far below the last road it was on, and knows a road by its surface.
    let roads = ["asphalt", "concrete"].map(blackbox_attrib::vlt_hash);
    let (mut last_road, mut deepest) = (f32::NEG_INFINITY, 0.0f32);
    let lanes = LANES
        .into_iter()
        .flat_map(|right| way.windows(2).map(move |w| w[0] + (w[1] - w[0]).cross(Vec3::Y).normalize_or_zero() * right));
    let down = |p: Vec3| world.ray_cast(up(p, 3.0), up(p, -4.0), &faces);
    for (i, p) in lanes.enumerate() {
        if i % (way.len() - 1) == 0 {
            last = None;
        }
        // A ray down the very edge two triangles share may miss both.
        let beside = p + Vec3::new(0.1, 0.0, 0.1);
        let Some(hit) = down(p).or_else(|| down(beside)) else {
            holes.push(p);
            last = None;
            continue;
        };
        let floor = Vec3::from_array(hit.point);
        floors.push((floor, owners[&hit.section]));
        if roads.contains(&hit.surface_hash) || i % (way.len() - 1) == 0 {
            last_road = floor.y;
        }
        deepest = deepest.max(last_road - floor.y);
        if let Some(before) = last {
            let wall = world.ray_cast(up(before, 0.6), up(floor, 0.6), &walls);
            blocked.extend(wall.map(|hit| hit.point));
            // The canyon's own road falls 36 cm a metre at its steepest.
            let rise = (floor.y - before.y).abs() / before.distance(floor).max(0.1);
            steps.extend((rise > 0.4).then_some((before, floor)));
        }
        last = Some(floor);
    }
    println!("{} places, {:.0} m", way.len(), way.windows(2).map(|w| w[0].distance(w[1])).sum::<f32>());
    let mut missing = Vec::new();
    for (at, &(place, _)) in floors.iter().enumerate().take(way.len()).step_by(LOOK) {
        let zone = index.visible.drivable_at([place.z, -place.x]).unwrap().section;
        assert!(index.visible.in_region(zone), "the game does not go into zone {zone} at {place}");
        let loaded = index.visible.sections_to_load(zone);
        let near = &floors[at.saturating_sub(AHEAD)..(at + AHEAD).min(way.len() - 1)];
        let gap = near.iter().find(|(_, owner)| !loaded.contains(owner));
        missing.extend(gap.map(|(gap, owner)| (place, zone, *gap, *owner)));
    }
    // From the middle of the road to both sides: where a car could leave the roads made here. The canyon's own has barriers
    // that break along its cliffs.
    let is_made = |[x, y]: [f32; 2]| super::between_the_cities([x, y]) && (x < BRIDGE_FROM || y > EXIT_TO);
    let middle = &floors[way.len() - 1..2 * (way.len() - 1)];
    let mut open = Vec::new();
    for pair in middle.windows(2).filter(|pair| is_made([pair[0].0.z, -pair[0].0.x])) {
        let (at, across) = (pair[0].0, (pair[1].0 - pair[0].0).cross(Vec3::Y).normalize_or_zero());
        for (side, across) in [("left", across), ("right", -across)] {
            // Outwards as far as a wall or the rock lets a car, and whether the ground ends before that.
            let falls = |at: Vec3| {
                let end = (at + across * OUT + Vec3::Y * 0.6).to_array();
                let hits = [&walls, &faces].map(|kind| world.ray_cast(up(at, 0.6), end, kind));
                let far = hits.iter().flatten().map(|hit| at.distance(hit.point.into())).fold(OUT, f32::min);
                let mut outwards = (1..).map(|step| step as f32 * STEP).take_while(|out| *out < far - 1.0);
                outwards.find(|out| down(at + across * *out).is_none())
            };
            // A ray may pass where two walls join.
            let falls = falls(at).filter(|_| falls(at + across.cross(Vec3::Y) * 0.3).is_some());
            open.extend(falls.map(|out| (side, [at.z, -at.x].map(f32::round), out)));
        }
    }
    println!("open sides: {open:?}");
    println!("at most {deepest:.1} m below the last road");
    println!("not loaded nearby: {missing:?}");
    println!("no floor: {holes:?}\nblocked: {blocked:?}\nsteps: {steps:?}");
    assert!(way.len() > 2000 && holes.is_empty() && blocked.is_empty() && steps.is_empty());
    assert!(missing.is_empty(), "not loaded nearby: {missing:?}");
    assert!(deepest < 10.0, "{deepest} m below the last road");
    assert!(open.is_empty(), "a car can leave the road made here at {open:?}");
}
