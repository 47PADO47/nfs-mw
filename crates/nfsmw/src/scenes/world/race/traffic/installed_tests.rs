//! The race road rule on the install's own races: it takes probes off side roads and starves no race.

use blackbox_collision::CollisionWorld;
use blackbox_roads::{Body, Goal};
use glam::{Vec2, Vec3};
use nfsmw_data::gameplay::{GameplayData, Race};

use crate::scenes::world::ai::{Focus, TrafficWorld};
use crate::scenes::world::race::barriers::switches;
use crate::scenes::world::race::shortcuts;
use crate::scenes::world::race::{RaceOptions, route, setup, startable};
use crate::scenes::world::scenery_groups::SceneryGroups;
use crate::scenes::world::space;

const SPEED: f32 = 50.0;
const EVERY: f32 = 200.0;
const PROBES: u32 = 24;

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR)"]
fn installed_traffic_race_population_the_road_rule_moves_traffic_to_the_race_and_starves_none() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let data = nfsmw_data::gameplay::load(&dir).unwrap();
    let index = nfsmw_data::world::WorldIndex::open(&dir, nfsmw_data::world::DEFAULT_TRACK).unwrap();
    let mut world = TrafficWorld::new(index.road_network.clone().unwrap());
    let collision = CollisionWorld::new(index.collision_grid.clone());
    let mut shares = Vec::new();
    for race in data.races.iter().filter(|race| race.finish.is_some() && startable::can_start(race)) {
        let Some(traffic) = race_traffic(&data, race) else { continue };
        let found = traffic.set_roads(&mut world, &index);
        if found.legs.iter().any(|leg| leg.missing()) {
            assert_eq!(race.race_type, Some(nfsmw_data::gameplay::RaceType::Tollbooth), "{}", race.name);
            eprintln!("{}: the search missed a leg", race.name);
            continue;
        }
        let lap = found.length / traffic.laps as f32;
        let (mut lanes, mut refused) = (0, 0);
        for step in 0..(lap / EVERY) as usize {
            let (at, along) = found.point_at(world.road_graph().0, step as f32 * EVERY).unwrap();
            let counted = world.count_probes(focus_at(at, along), PROBES, &collision);
            lanes += counted.0;
            refused += counted.1;
        }
        if lanes == refused {
            // A short closed course can fit entirely inside the minimum
            // probe radius. Check its geometry instead of excluding short laps.
            let points: Vec<_> = (0..=(lap / 5.0) as usize)
                .filter_map(|i| found.point_at(world.road_graph().0, i as f32 * 5.0).map(|p| p.0))
                .collect();
            let span = points.iter().flat_map(|p| points.iter().map(move |q| p.distance(*q))).fold(0.0_f32, f32::max);
            assert!(!points.is_empty());
            // This probe drives at SPEED and looks within 45 degrees of the
            // forward vector. Even its outermost ray adds the positive projection.
            let minimum =
                crate::settings::TrafficPolicy::default().spawn_min as f32 + SPEED * std::f32::consts::FRAC_1_SQRT_2;
            eprintln!("{}: no road in {lanes} probes, span {span:.1} m", race.name);
            if span + 5.0 + blackbox_roads::SEARCH_RADIUS < minimum {
                continue;
            }
        }
        shares.push((refused as f32 / lanes.max(1) as f32, lanes - refused, race.name.clone()));
    }
    shares.sort_by(|a, b| a.0.total_cmp(&b.0));
    let mean = shares.iter().map(|share| share.0).sum::<f32>() / shares.len() as f32;
    eprintln!("{} races; off the race's roads: mean {:.0} %", shares.len(), 100.0 * mean);
    for share in shares.iter().filter(|share| share.1 == 0) {
        eprintln!("no road: {}", share.2);
    }
    for share in [shares.first(), shares.get(shares.len() / 2), shares.last()].into_iter().flatten() {
        eprintln!("{:.0} % off, {} on: {}", 100.0 * share.0, share.1, share.2);
    }
    assert!(shares.len() > 200, "the install has more than 200 races with a finish line: {}", shares.len());
    assert!(shares.iter().all(|share| share.1 > 0), "a race has no road for its traffic");
    assert!(mean > 0.0);
}

fn focus_at(at: Vec3, along: Vec3) -> Focus {
    let (map, way) = (space::to_render(at.to_array()), space::to_render(along.to_array()));
    let body = Body {
        position: at,
        velocity: along * SPEED,
        forward: Vec2::new(along.x, along.z),
        half_width: 1.0,
        half_length: 2.5,
    };
    Focus { position: [map.x, map.y], heading: way.y.atan2(way.x), speed: SPEED, body: Some(body) }
}

/// What a race of the install gives its ambient traffic.
pub(in crate::scenes::world) struct RaceTraffic {
    pub density: u32,
    pub pattern: Option<String>,
    /// Physics space.
    pub start: Vec3,
    pub goal: Goal,
    pub gates: Vec<blackbox_race::Gate>,
    laps: u32,
    barriers: Vec<String>,
    shortcuts: Vec<nfsmw_data::gameplay::ShortcutMarker>,
}

impl RaceTraffic {
    /// Gives `world` the roads of the race, searched with its walls up as the race start does.
    pub fn set_roads(&self, world: &mut TrafficWorld, index: &nfsmw_data::world::WorldIndex) -> blackbox_roads::Route {
        let mut groups = SceneryGroups::new(index.scenery_groups.clone());
        for wall in switches(self.barriers.iter().map(String::as_str), &groups.clone()) {
            groups.switch(wall.group, Some(wall.turned));
        }
        let lines = groups.active_barriers(&index.track_barriers);
        let found = world.build_race_route(self.goal, &self.gates, &lines);
        let (main, shortcuts) = shortcuts::plan(world, std::sync::Arc::new(found), &self.shortcuts, &lines);
        world.set_race_roads(Some(&main), shortcuts.iter().map(|s| &s.path));
        std::sync::Arc::unwrap_or_clone(main)
    }
}

/// The traffic of the installed race with the event id or the collection name `name`.
pub(in crate::scenes::world) fn installed_race_traffic(dir: &game_install::GameDir, name: &str) -> RaceTraffic {
    let data = nfsmw_data::gameplay::load(dir).unwrap();
    let race = data
        .races
        .iter()
        .find(|race| race.event.as_deref() == Some(name) || race.name == name)
        .expect("the race is in the install");
    race_traffic(&data, race).expect("the race has a course")
}

fn race_traffic(data: &GameplayData, race: &Race) -> Option<RaceTraffic> {
    let course = setup::course_of(data, race, &RaceOptions::default()).ok()?;
    let heading = super::super::grid::spawn_heading(race.start?.heading_deg);
    let forward = Vec3::from(space::to_physics(Vec3::new(heading.cos(), heading.sin(), 0.0)));
    Some(RaceTraffic {
        density: super::density(&race.params, None),
        pattern: race.params.traffic_pattern.clone(),
        start: course.start,
        goal: Goal { position: course.start, forward },
        gates: route::gates_of(&course),
        laps: course.laps.max(1),
        barriers: race.barriers.clone(),
        shortcuts: race.params.shortcuts.iter().filter_map(|key| data.shortcut(*key)).copied().collect(),
    })
}
