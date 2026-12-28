use super::*;
use nfsmw_career::story::chase_16_2_1::{CHASE_CALL_ID, COP_SPAWN_COUNT, CopKind};
use nfsmw_data::gameplay::PlaneTrigger;

const RACE: &str = "race_bin_16/16_2_1_d_day_intro";

#[test]
fn scripted_police_remain_allowed_after_suppressing_new_pursuits() {
    let mut zones: [Option<Zone>; 4] = [None, None, None, None];
    zones[COPS] = sphere();
    zones[BAIL] = Some(Zone::Sphere(SphereTrigger {
        key: 3,
        name: format!("{RACE}/bail_trigger"),
        position: Vec3::X * 100.0,
        radius: 5.0,
        threshold_speed: 0.0,
    }));
    let mut run = ChaseRun::from_zones(zones);
    assert!(!run.cops_allowed());
    run.update(inside(), 0.0);
    assert!(run.cops_allowed());
    run.update(inside(), 1.0);
    assert!(run.cops_allowed());
    let events = run.update(outside(), 1.0);
    assert!(events.contains(&ChaseEvent::NoNewPursuits));
    assert!(run.cops_allowed());
}

/// A sphere volume of radius 5 m at the origin.
fn sphere() -> Option<Zone> {
    Some(Zone::Sphere(SphereTrigger {
        key: 1,
        name: format!("{RACE}/call_from_mia"),
        position: Vec3::ZERO,
        radius: 5.0,
        threshold_speed: 0.0,
    }))
}

fn inside() -> Vec3 {
    Vec3::ZERO
}

fn outside() -> Vec3 {
    Vec3::X * 100.0
}

/// A run whose volume is only the one at `slot` (0 call, 1 kill, 2 cops, 3 bail).
fn run_with(slot: usize) -> ChaseRun {
    let mut zones: [Option<Zone>; 4] = [None, None, None, None];
    zones[slot] = sphere();
    ChaseRun::from_zones(zones)
}

#[test]
fn a_trigger_fires_when_the_player_goes_in_not_while_inside() {
    let mut inside_now = [false; 4];
    assert_eq!(enter_edges(&mut inside_now, [true, false, false, false]), [true, false, false, false]);
    assert_eq!(enter_edges(&mut inside_now, [true, false, false, false]), [false; 4]);
    assert_eq!(enter_edges(&mut inside_now, [false; 4]), [false; 4]);
    assert_eq!(enter_edges(&mut inside_now, [true, false, false, false]), [true, false, false, false]);
}

#[test]
fn a_trigger_child_is_found_by_its_full_name_as_a_box_or_a_sphere() {
    let mut data = GameplayData::default();
    data.spheres.push(SphereTrigger {
        key: 2,
        name: format!("{RACE}/kill_engine"),
        position: Vec3::ZERO,
        radius: 3.0,
        threshold_speed: 0.0,
    });
    assert!(matches!(zone_named(&data, RACE, "kill_engine"), Some(Zone::Sphere(_))));
    assert!(zone_named(&data, RACE, "bail_trigger").is_none());
    assert!(zone_named(&data, "race_bin_16/other", "kill_engine").is_none());
}

#[test]
fn the_call_trigger_requests_phone_call_10_once() {
    let mut run = run_with(CALL);
    assert!(run.update(outside(), 1.0).is_empty());
    let events = run.update(inside(), 1.0);
    assert_eq!(events, vec![ChaseEvent::PlaceCall { id: CHASE_CALL_ID }]);
    assert!(run.update(inside(), 1.0).is_empty(), "the call is requested once");
}

#[test]
fn the_backup_sabotage_comes_15_seconds_after_the_call_trigger() {
    let mut run = run_with(CALL);
    run.step(inside(), 0.0, false);
    let mut sabotaged_at = None;
    for frame in 1..=20 {
        // The call never starts here, so only the backup timer can sabotage the engine.
        let events = run.step(inside(), 1.0, false);
        if events.contains(&ChaseEvent::SabotageEngine { secs: SABOTAGE_SECS }) {
            sabotaged_at = Some(frame);
        }
    }
    assert_eq!(sabotaged_at, Some(15));
}

#[test]
fn the_kill_trigger_sabotages_the_engine_at_once() {
    let mut run = run_with(KILL);
    assert_eq!(run.update(inside(), 0.1), vec![ChaseEvent::SabotageEngine { secs: SABOTAGE_SECS }]);
    assert!(run.update(outside(), 0.1).is_empty());
    assert!(run.update(inside(), 0.1).is_empty(), "one sabotage per run");
}

#[test]
fn the_cop_trigger_turns_the_cops_on_and_spawns_two_mid_size_cars() {
    let mut run = run_with(COPS);
    assert_eq!(
        run.update(inside(), 0.1),
        vec![ChaseEvent::CopsOn, ChaseEvent::SpawnCops { count: COP_SPAWN_COUNT, kind: CopKind::MidSize }]
    );
}

#[test]
fn the_opening_races_started_call_ends_it_11_seconds_later_with_the_fade_at_8() {
    let mut zones: [Option<Zone>; 4] = [None, None, None, None];
    zones[CALL] = sphere();
    let mut run = ChaseRun::from_zones_with(zones, nfsmw_career::story::chase_16_2_1::OPENING_SCRIPT);
    assert_eq!(run.update(inside(), 0.0), vec![ChaseEvent::PlaceCall { id: CHASE_CALL_ID }]);
    let mut fade_at = None;
    let mut post_at = None;
    for frame in 1..=40 {
        for event in run.update(outside(), 1.0) {
            match event {
                ChaseEvent::FadeOn => fade_at = Some(frame),
                ChaseEvent::PostRace => post_at = Some(frame),
                _ => {}
            }
        }
    }
    assert_eq!(fade_at, Some(1 + 8), "8 s after the call starts, one frame after the trigger");
    assert_eq!(post_at, Some(1 + 11), "3 s after the fade");
    assert!(run.is_finished());
    assert!(run.update(outside(), 1.0).is_empty(), "nothing is emitted after the race ends");
}

#[test]
fn the_chases_started_call_ends_nothing_and_its_engine_does() {
    let mut run = run_with(CALL);
    assert_eq!(run.update(inside(), 0.0), vec![ChaseEvent::PlaceCall { id: CHASE_CALL_ID }]);
    let mut events = Vec::new();
    for _ in 1..=16 {
        events.extend(run.update(outside(), 1.0));
    }
    assert_eq!(events, vec![ChaseEvent::SabotageEngine { secs: SABOTAGE_SECS }], "the backup at 15 s, no fade");
    assert!(!run.is_finished(), "the call start does not end 16.2.1");
}

/// A plane across the x axis at the origin, facing along +z (heading 0), 20 m wide.
fn plane() -> PlaneTrigger {
    PlaneTrigger {
        key: 3,
        name: format!("{RACE}/call_from_mia"),
        position: Vec3::ZERO,
        heading_deg: 0.0,
        width: 20.0,
        resets_player: false,
    }
}

#[test]
fn the_prologue_triggers_are_planes_and_are_found_by_name() {
    let mut data = GameplayData::default();
    data.planes.push(plane());
    assert!(matches!(zone_named(&data, RACE, "call_from_mia"), Some(Zone::Plane(_))));
}

#[test]
fn a_fast_car_crossing_a_plane_in_one_step_is_caught() {
    let zone = Zone::Plane(plane());
    let before = Vec3::new(0.0, 0.0, -20.0);
    let after = Vec3::new(0.0, 0.0, 20.0);
    assert!(!zone.contains(before) && !zone.contains(after), "neither end is inside the 1 m slab");
    assert!(zone.touched(before, after), "the step passes through it");
}

#[test]
fn a_step_beside_or_short_of_the_plane_misses_it() {
    let zone = Zone::Plane(plane());
    assert!(!zone.touched(Vec3::new(30.0, 0.0, -20.0), Vec3::new(30.0, 0.0, 20.0)), "beside the 20 m width");
    assert!(!zone.touched(Vec3::new(0.0, 0.0, -20.0), Vec3::new(0.0, 0.0, -5.0)), "short of it");
    assert!(!zone.touched(Vec3::new(0.0, 80.0, -20.0), Vec3::new(0.0, 80.0, 20.0)), "far above it");
}

#[test]
fn the_breakdown_ends_the_race_21_seconds_after_the_call_trigger() {
    let mut zones: [Option<Zone>; 4] = [None, None, None, None];
    zones[CALL] = Some(Zone::Plane(plane()));
    let mut run = ChaseRun::from_zones(zones);
    run.update(Vec3::new(0.0, 0.0, -10.0), 0.1);
    let mut post = None;
    for frame in 0..=400 {
        let point = Vec3::new(0.0, 0.0, 10.0 + frame as f32);
        if run.update(point, 0.1).contains(&ChaseEvent::PostRace) {
            post = Some(frame as f32 * 0.1);
        }
    }
    // 15 s of backup timer, 5 s of stumbling engine and 1 s to the end.
    let post = post.expect("the race ends");
    assert!((post - 21.0).abs() < 0.35, "{post}");
    assert!(run.is_finished());
}

#[test]
fn the_engine_blows_five_seconds_after_the_kill_trigger() {
    let mut run = ChaseRun::from_zones([None, Some(Zone::Plane(plane())), None, None]);
    assert!(!run.engine_blown(), "not before the sabotage");
    run.step(Vec3::new(0.0, 0.0, -1.0), 0.0, false);
    let events = run.step(Vec3::new(0.0, 0.0, 1.0), 0.0, false);
    assert!(events.contains(&ChaseEvent::SabotageEngine { secs: SABOTAGE_SECS }));
    run.step(Vec3::new(0.0, 0.0, 2.0), SABOTAGE_SECS - 0.1, false);
    assert!(!run.engine_blown());
    run.step(Vec3::new(0.0, 0.0, 3.0), 0.2, false);
    assert!(run.engine_blown());
}

#[test]
fn the_cops_spawn_at_the_races_own_spawn_points_facing_their_markers() {
    use nfsmw_data::gameplay::{CopSpawn, Placement};
    let spawn = |name: &str, x: f32, heading_deg: f32| CopSpawn {
        key: 1,
        name: name.into(),
        placement: Placement { position: Vec3::new(x, 100.0, 800.0), heading_deg },
    };
    let data = GameplayData {
        cop_spawns: vec![
            spawn("16_2_1_d_day_intro/cop_spawn_1", 11.0, 0.0),
            spawn("16_2_1_d_day_intro/cop_spawn_2", 21.0, 90.0),
            spawn("16_2_3_sprint/cop_spawn_1", 99.0, 0.0),
        ],
        ..Default::default()
    };
    let points = cop_points(&data, "16_2_1_d_day_intro");
    assert_eq!(points.len(), 2, "only this race's points");
    assert_eq!(points[0].0, Vec3::new(11.0, 100.0, 800.0));
    assert!((points[0].1 - Vec3::Z).length() < 1e-5, "heading 0 faces +z");
    assert!((points[1].1 - Vec3::new(-1.0, 0.0, 0.0)).length() < 1e-5, "heading 90 faces -x");
    assert!(cop_points(&data, "16_1_0_partial_dday").is_empty());
}

#[test]
fn the_two_d_day_races_run_their_own_scripts() {
    use nfsmw_career::story::chase_16_2_1::{CHASE_SCRIPT, OPENING_SCRIPT, script_of};
    assert_eq!(script_of(CHASE_EVENT), Some(CHASE_SCRIPT));
    assert_eq!(script_of("16.1.0"), Some(OPENING_SCRIPT), "the opening race's call ends it");
    assert_eq!(script_of("16.2.2"), None);
}

/// The world's sounds without a recording's bank of their own: the chase's engine failure reaches the moment stream once
/// and without a place, and driving into a shop plays the entry cue once (`docs/specs/frontend-audio.md`).
#[test]
#[ignore = "needs installed cars, roads and world collision (set NFSMW_GAME_DIR)"]
fn installed_world_sends_the_engine_failure_and_the_entry_cue() {
    use crate::app::test_backend::NullBackend;
    use crate::audio::menu::take as take_cues;
    use crate::input::ActionState;
    use crate::scenes::world::drive::STEP;
    use crate::scenes::world::entry_zones::{EntryZones, Zone as EntryZone, ZoneKind};
    use crate::scenes::world::{DriveOptions, Options};
    use crate::viewer::Scene;
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("NFSMW_GAME_DIR")).unwrap();
    let options = Options {
        at: Some([2151.0, 1399.0]),
        height: 40.0,
        heading: 45.0,
        pitch: -20.0,
        fog_distance: 1500.0,
        wait_for_load: true,
        drive: Some(DriveOptions { car: "CARRERAGT".into(), script: None }),
    };
    let mut scene = WorldScene::open(&dir, options).unwrap();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    scene.init(&mut renderer).unwrap();
    let input = ActionState::default();
    let ready = (0..20_000).any(|_| {
        scene.update(&mut renderer, &input, STEP);
        scene.ready()
    });
    assert!(ready, "the installed world loads");
    scene.entry.zones = EntryZones::default();
    let mut frames = |scene: &mut WorldScene| {
        take_cues();
        (0..60).for_each(|_| scene.update(&mut renderer, &input, STEP));
        take_cues()
    };
    frames(&mut scene);
    scene.take_world_effect_audio();

    scene.apply_chase_event(ChaseEvent::SabotageEngine { secs: SABOTAGE_SECS });
    let moments: Vec<_> = scene.take_world_effect_audio().iter().map(|sound| (sound.moment, sound.position)).collect();
    assert_eq!(moments, [(Some(blackbox_attrib::vlt_hash("engine_breakdown")), Vec3::ZERO)]);
    frames(&mut scene);
    assert!(scene.take_world_effect_audio().iter().all(|sound| sound.moment.is_none()), "sent once");

    let centre = scene.players.lead().expect("the player's car").position();
    let shop = EntryZone {
        kind: ZoneKind::AutoShop,
        race_type: None,
        name: "test".into(),
        centre,
        radius: 30.0,
        respawn: None,
    };
    scene.entry.zones = EntryZones { zones: vec![shop], ..EntryZones::default() };
    assert_eq!(frames(&mut scene), [19], "one cue on the way in");
    assert!(frames(&mut scene).is_empty(), "none while the car stays");
    scene.entry.zones = EntryZones::default();
    assert!(frames(&mut scene).is_empty(), "none on the way out");
}
