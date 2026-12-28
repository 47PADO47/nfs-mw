//! Installed route diagnostics including the actual wall switches used by race entry.
use super::*;
use crate::scenes::world::race::{RaceOptions, barriers::switches, grid::spawn_heading, setup, startable};
use crate::scenes::world::scenery_groups::SceneryGroups;
use blackbox_roads::{SegmentIndex, closest_segment, flags, mark_barrier_crossings};

#[test]
#[ignore = "needs installed game world and authored race gates"]
fn installed_race_routes_with_live_barriers() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let data = nfsmw_data::gameplay::load(&dir).unwrap();
    let track = nfsmw_data::world::WorldIndex::open(&dir, nfsmw_data::world::DEFAULT_TRACK).unwrap();
    let mut net = track.road_network.clone().unwrap();
    let index = SegmentIndex::build(&net);
    let mut traffic = crate::scenes::world::ai::TrafficWorld::new(net.clone());
    let (mut checked, mut legs, mut branches) = (0, 0, 0);
    let mut failures = Vec::new();
    for race in data.races.iter().filter(|r| r.finish.is_some() && startable::can_start(r)) {
        let Ok(mut course) = setup::course_of(&data, race, &RaceOptions::default()) else { continue };
        let Some(spawn) = race.start else { continue };
        course.laps = 1;
        let heading = spawn_heading(spawn.heading_deg);
        let forward = Vec3::from(space::to_physics(Vec3::new(heading.cos(), heading.sin(), 0.0)));
        let start = Goal { position: course.start, forward };
        let gates = gates_of(&course);
        let mut groups = SceneryGroups::new(track.scenery_groups.clone());
        for wall in switches(race.barriers.iter().map(String::as_str), &groups) {
            groups.switch(wall.group, Some(wall.turned));
        }
        let lines = groups.active_barriers(&track.track_barriers);
        let exempt: Vec<_> = closest_segment(&net, &index, start.position, start.forward, 1.0, Default::default())
            .and_then(|hit| net.segment(hit.segment).road)
            .into_iter()
            .collect();
        let route = traffic.build_race_route(start, &gates, &lines);
        let markers: Vec<_> = race.params.shortcuts.iter().filter_map(|k| data.shortcut(*k).copied()).collect();
        let (main, shortcuts) = shortcuts::plan(&traffic, Arc::new(route), &markers, &lines);
        mark_barrier_crossings(&mut net, &index, &lines, &exempt);
        let both = flags::CROSSES_BARRIER | flags::CROSSES_DRIVE_THROUGH_BARRIER;
        let event = crate::career::race_event_id(race);
        let missing = main.legs.iter().filter(|leg| leg.missing()).count();
        let walls: Vec<_> = main
            .steps
            .iter()
            .chain(shortcuts.iter().flat_map(|s| &s.line.steps))
            .filter(|s| net.segment(s.segment).has(both))
            .map(|s| s.segment)
            .collect();
        if missing > 0 || !walls.is_empty() {
            eprintln!("{event} {:?} missing={missing}, closed segments={walls:?}", race.race_type);
            // Solo time trials can use straight-line progress on an unconnected leg.
            if race.race_type != Some(RaceType::Tollbooth) {
                failures.push(event);
            }
        }
        legs += main.legs.len();
        branches += shortcuts.len();
        for seg in &mut net.segments {
            seg.flags &= !both;
        }
        checked += 1;
    }
    eprintln!("{checked} courses, {legs} legs, {branches} shortcut paths");
    assert!(checked > 200 && legs > 2000 && branches > 600);
    assert!(failures.is_empty(), "opponents must be able to follow these events: {failures:?}");
}

#[test]
#[ignore = "installed road and collision data"]
fn installed_start_surface_diagnostic() {
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let data = nfsmw_data::gameplay::load(&dir).unwrap();
    let index = nfsmw_data::world::WorldIndex::open(&dir, nfsmw_data::world::DEFAULT_TRACK).unwrap();
    let mut collision = blackbox_collision::CollisionWorld::new(index.collision_grid.clone());
    for section in index.sections.iter().filter(|s| s.is_spatial()) {
        let bytes = dir.read_range(&index.stream_file, u64::from(section.file_offset), section.size as usize).unwrap();
        for pack in blackbox_collision::read_collision_packs(&bytes).unwrap() {
            collision.insert(pack);
        }
    }
    let net = index.road_network.as_ref().unwrap();
    let traffic = crate::scenes::world::ai::TrafficWorld::new(net.clone());
    let (mut checked, mut fields, mut slots) = (0, 0, 0);
    for race in data.races.iter().filter(|r| r.finish.is_some() && startable::can_start(r)) {
        let Some(spawn) = race.start else { continue };
        if setup::course_of(&data, race, &RaceOptions::default()).is_err() {
            continue;
        }
        if !race.params.rolling_start {
            use crate::scenes::world::race::{grid, nis_grid, start};
            for career in [false, true] {
                let options = RaceOptions { career, opponents: (!career).then_some(6), ..Default::default() };
                let opponents = setup::opponents_of(&data, race, &options, &|name| Some(name.to_owned()));
                // Placement needs a model name. No vehicle physics or graphics are loaded in this check.
                let mut plan = start::plan_racers(race, &spawn, &opponents, &["PUNTO".into()], true);
                assert_eq!(plan.len(), opponents.len() + 1);
                grid::road_slots(Some(&traffic), &spawn, &opponents, &mut plan);
                if let Some(scene) = nis_grid::grid_scene(race, career)
                    && let Ok(ends) = crate::scenes::world::nis::intro_grid(&dir, &scene, start::start_spawn(&spawn))
                {
                    nis_grid::stand_on(&mut plan, &ends);
                }
                for car in &mut plan {
                    car.spawn = grid::at_road_height(Some(&traffic), car.spawn);
                }
                grid::fit_to_ground(&mut plan, &collision);
                for (i, racer) in plan.iter().enumerate() {
                    let p = racer.spawn.position;
                    let road = space::ground_below(&collision, p.x, p.y, p.z + 2.0, p.z - 98.0);
                    assert!(road.is_some(), "{} career={career} slot {i} has no ground at {p:?}", race.name);
                    for other in &plan[..i] {
                        let gap = (other.spawn.position - p).truncate();
                        assert!(gap.length() >= 2.0, "{} career={career} stacked cars in slot {i}", race.name);
                    }
                }
                fields += 1;
                slots += plan.len();
            }
        }
        let grid =
            Spawn { position: space::to_render(spawn.position.to_array()), heading: spawn_heading(spawn.heading_deg) };
        let point = crate::scenes::world::race::grid::at_road_height(Some(&traffic), grid).position;
        let anchor = crate::scenes::world::race::grid::intro_ground(Some(&traffic), &collision, grid)
            .unwrap_or_else(|| panic!("scene cannot reach the start road: {}", race.name));
        let surface = space::ground_below(&collision, point.x, point.y, point.z + 2.0, point.z - 98.0).unwrap();
        assert!((anchor - surface).abs() < 0.01, "{} scene and grid disagree", race.name);
        // Keep the existing deck where a short cast already finds it, including stacked streets.
        let p = grid.position;
        if let Some(near) = space::ground_below(&collision, p.x, p.y, p.z + 2.0, p.z - 10.0) {
            assert!((anchor - near).abs() < 0.01, "{} scene changed decks", race.name);
        }
        checked += 1;
    }
    eprintln!("{checked} start markers, {fields} standing grids and {slots} car positions");
    assert!(fields >= 400 && slots > 1500);
    assert!(checked > 200);
}
