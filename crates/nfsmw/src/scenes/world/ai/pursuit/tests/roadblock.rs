//! The roadblocks in a chase: built whole, kept while their cars stand, dodged, recruited from, released and asked for
//! again. Spec: `docs/specs/ai-pursuit-roadblocks.md`. The four-lane road is 2 km long along z with room for
//! a spike layout. The player drives from z = -150, so the site is about z = 100.

use blackbox_collision::CollisionWorld;
use blackbox_pursuit::EndReason;

use super::free_roam::see;
use super::*;
use crate::scenes::world::ai::PlayerView;
use crate::scenes::world::ai::roadblock::Cause;

mod dispatch;

fn view_at(z: f32) -> PlayerView {
    PlayerView {
        nos_input: false,
        nitrous_boost: 0.0,
        velocity: (space::to_render(Vec3::Z.to_array())) * (20.0),
        position: space::to_render([0.0, 0.0, z]),
        forward: space::to_render(Vec3::Z.to_array()),
        speed: 20.0,
        nitrous: 0.0,
    }
}

fn chase(heat: u32) -> TrafficWorld {
    let mut world = TrafficWorld::new(roadblock_road());
    let mut renderer = NullBackend::new(Capabilities::baseline("null", GraphicsApi::Vulkan));
    world.add_cop_model(cop_model(&mut renderer, "copx", player()));
    world.police.set_forced_pursuit(true);
    world.start_pursuit(heat, vec![wave()], player());
    assert_eq!(world.police.level(), Some(heat));
    world
}

fn build(world: &mut TrafficWorld, cause: Cause) -> Result<usize, String> {
    world.build_roadblock(cause, view_at(-150.0), &floor(), None, &SurfaceTable::default())
}

fn run(world: &mut TrafficWorld, dt: f32, z: f32) {
    world.roadblocks.tick_lottery(dt);
    world.sample_roadblocks(dt, Vec3::new(0.0, 0.0, z));
    world.update_roadblocks(dt, view_at(z), &floor(), None, &SurfaceTable::default());
}

fn group_cars(world: &TrafficWorld) -> usize {
    world.cars.iter().filter(|car| car.roadblock_group().is_some()).count()
}

#[test]
fn a_roadblock_is_built_whole_with_its_cars_in_one_group_and_its_strips() {
    let mut world = chase(9);
    let placed = build(&mut world, Cause::Console).unwrap();
    assert!(placed >= 1);
    assert_eq!(world.roadblocks.count(), 1);
    assert_eq!(group_cars(&world), placed, "every car carries the roadblock's group");
    let strips = world.roadblocks.strips();
    assert!(!strips.is_empty(), "heat 9 takes the spike layouts every time");
    assert!(strips.iter().all(|strip| strip.half[1] > 3.0), "the strip has the installed prop's 6.5 m width");
    let stats = world.roadblocks.stats();
    assert_eq!((stats.deployed, stats.dodged), (1, 0));
    assert!(stats.props_deployed >= strips.len() as u32);
    assert!(world.police.cost_to_state() >= 500 + 250 * stats.props_deployed, "the roadblock and each prop cost");
}

#[test]
fn a_second_roadblock_cannot_stand_on_the_first() {
    let mut world = chase(5);
    build(&mut world, Cause::Console).unwrap();
    let again = build(&mut world, Cause::Console);
    assert!(again.is_err_and(|e| e.contains("another vehicle")), "occupied sites are refused");
    assert_eq!(world.roadblocks.count(), 1);
}

#[test]
fn a_site_where_no_car_can_stand_builds_nothing_not_a_part() {
    let mut world = chase(5);
    let nothing = CollisionWorld::new(None);
    let built = world.build_roadblock(Cause::Console, view_at(-150.0), &nothing, None, &SurfaceTable::default());
    assert!(built.is_err());
    assert_eq!(group_cars(&world), 0, "no partial layout is left behind");
    assert_eq!(world.roadblocks.count(), 0);
}

#[test]
fn passing_the_roadblock_dodges_it_once() {
    let mut world = chase(9);
    build(&mut world, Cause::Console).unwrap();
    run(&mut world, 0.25, -150.0);
    assert_eq!(world.roadblocks.stats().dodged, 0);
    run(&mut world, 0.25, 160.0);
    run(&mut world, 0.25, 200.0);
    let stats = world.roadblocks.stats();
    assert_eq!(stats.dodged, 1);
    assert!(stats.spike_strips_dodged >= 1, "the strips of a dodged roadblock count as dodged");
    assert!(!world.roadblocks.forces_follow(), "a passed roadblock no longer holds the follow formation");
}

#[test]
fn a_whole_roadblock_holds_the_follow_formation() {
    let mut world = chase(5);
    build(&mut world, Cause::Console).unwrap();
    run(&mut world, 0.25, -150.0);
    assert!(world.roadblocks.forces_follow());
}

#[test]
fn a_roadblock_with_no_car_left_is_released_and_the_next_one_may_stand() {
    let mut world = chase(9);
    build(&mut world, Cause::Console).unwrap();
    world.cars.retain(|car| car.roadblock_group().is_none());
    run(&mut world, 0.6, -150.0);
    assert_eq!(world.roadblocks.count(), 0, "no cars, no roadblock");
    assert!(world.roadblocks.strips().is_empty(), "its strips go with it");
    build(&mut world, Cause::Console).expect("the pursuit has no roadblock now, so it may have another");
    assert_eq!(world.roadblocks.stats().deployed, 2);
}

#[test]
fn the_lottery_builds_a_roadblock_after_the_minimum_delay_and_two_rolls() {
    let mut world = chase(9);
    for _ in 0..50 {
        see(&mut world, true);
    }
    assert!(world.police.pursuit_secs() > 10.0, "the minimum support delay of heat 9 has passed");
    let mut seconds = 0.0;
    while world.roadblocks.count() == 0 && seconds < 40.0 {
        run(&mut world, 0.5, -150.0);
        seconds += 0.5;
    }
    assert_eq!(world.roadblocks.count(), 1, "built within two rolls (8 to 12 s each) at 100 percent");
    assert!(seconds >= 8.0, "not before the first wait: {seconds}");
    assert!(!world.roadblocks.dispatcher_latched(), "the latch is met");
}

#[test]
fn nothing_is_asked_for_before_the_minimum_delay() {
    let mut world = chase(9);
    for _ in 0..80 {
        run(&mut world, 0.5, -150.0);
    }
    assert_eq!(world.roadblocks.count(), 0, "the pursuit has not lasted the minimum delay");
}

#[test]
fn an_accepted_ram_request_delays_the_ordinary_roadblock_lottery() {
    let mut world = chase(9);
    for _ in 0..50 {
        see(&mut world, true);
    }
    assert!(world.ask_support(support(Strategy::Ram)));
    for _ in 0..60 {
        run(&mut world, 0.25, -150.0);
        assert_eq!(world.roadblocks.count(), 0, "ram selection must postpone the ordinary lottery for 15 s");
        assert!(!world.roadblocks.dispatcher_latched());
        assert!(!world.ask_support(support(Strategy::Ram)), "an existing order refuses another request");
    }
    for _ in 0..60 {
        run(&mut world, 0.5, -150.0);
        if world.roadblocks.count() > 0 {
            break;
        }
    }
    assert_eq!(world.roadblocks.count(), 1, "rejected requests must not refresh the delay indefinitely");
}

#[test]
fn a_target_that_stays_near_the_roadblock_makes_it_recruit_one_car() {
    let mut world = chase(5);
    build(&mut world, Cause::Console).unwrap();
    let cars = group_cars(&world);
    let required = world.pursuit.as_ref().unwrap().budget.required();
    for _ in 0..30 {
        run(&mut world, 1.0, -150.0);
    }
    assert_eq!(group_cars(&world), cars - 1, "the roadblock gave one car to the chase");
    assert_eq!(world.roadblocks.stats().recruited, 1);
    assert_eq!(cop_count(&world), 1, "and it is an ordinary pursuit cop now");
    let now = world.pursuit.as_ref().unwrap().budget.required();
    assert!(now > required, "the recruit is one more cop to evade: {required} -> {now}");
}

#[test]
fn a_roadblock_within_sixty_metres_sees_the_exposed_player() {
    let mut world = chase(5);
    build(&mut world, Cause::Console).unwrap();
    run(&mut world, 0.25, -150.0);
    assert!(!world.roadblocks.sees_player(), "250 m away is out of its sight");
    run(&mut world, 0.25, 60.0);
    assert!(world.roadblocks.sees_player(), "within 60 m it sees the player");
}

#[test]
fn a_hidden_player_does_not_arm_a_roadblock_or_give_it_arrest_distance() {
    use crate::scenes::world::ai::cop_manager::square_zone;
    let mut world = chase(5);
    world.stop_pursuit();
    world.police.set_hidden_zones(vec![square_zone(200.0)]);
    world.update_police(0.25, &view_at(60.0), &|_, _| true);
    assert!(world.hidden_from_cars());
    world.start_pursuit(5, vec![wave()], player());
    build(&mut world, Cause::Console).unwrap();
    let at = Vec3::new(0.0, 0.0, 60.0);
    world.update_budget(0.1, support_focus(60.0));
    world.sample_roadblocks(21.0, at);
    assert!(!world.roadblocks.sees_player());
    assert_eq!(world.roadblocks.stats().recruited, 0);
    assert!(world.nearest_matched_cop_position(at).is_none());
    assert!(world.cars.iter().all(|car| !car.was_engaged()));
    world.police.set_hidden_zones(Vec::new());
    world.update_police(0.1, &view_at(60.0), &|_, _| true);
    world.sample_roadblocks(0.1, at);
    assert!(world.roadblocks.sees_player());
    assert_eq!(world.roadblocks.stats().recruited, 0);
    assert!(world.nearest_matched_cop_position(at).is_some());
}

#[test]
fn heavy_support_builds_its_roadblock_of_suvs() {
    let mut world = chase(5);
    let mut renderer = NullBackend::new(Capabilities::baseline("null", GraphicsApi::Vulkan));
    world.add_cop_model(cop_model(&mut renderer, "copsuv", player()));
    let placed = build(&mut world, Cause::Heavy { big_suv: 100.0 }).unwrap();
    assert!(placed >= 1);
    assert!(world.cars.iter().filter(|c| c.roadblock_group().is_some()).all(|c| c.name.eq_ignore_ascii_case("copsuv")));
}

#[test]
fn an_escape_leaves_the_roadblocks_standing_and_ending_by_hand_takes_them_away() {
    let mut world = chase(9);
    build(&mut world, Cause::Console).unwrap();
    let cars = group_cars(&world);
    world.end_pursuit(EndReason::Evaded);
    assert_eq!(group_cars(&world), cars, "the cars stay until they are retired like unseen traffic");
    assert!(!world.roadblocks.strips().is_empty(), "the strips are still on the road");
    world.stop_pursuit();
    assert_eq!(group_cars(&world), 0);
    assert!(world.roadblocks.strips().is_empty());
}

#[test]
fn roadblock_cars_do_not_look_for_the_player_themselves() {
    let mut world = chase(9);
    build(&mut world, Cause::Console).unwrap();
    world.player_position = Some(Vec3::new(0.0, 0.0, 99.0));
    world.update_sight(0.25, &|_, _| None);
    assert!(!world.sighting(9).seen, "a roadblock car is not a sighting cop; the roadblock's own rule sees");
}

/// Roaming patrols beyond the site. At heat one the site always takes a two-car plain layout.
fn chase_with_far_patrols(unseen: f32) -> TrafficWorld {
    let mut world = chase(1);
    let mut renderer = NullBackend::new(Capabilities::baseline("null", GraphicsApi::Vulkan));
    super::free_roam::patrol(&mut world, &mut renderer, Vec3::new(2.0, 0.0, 180.0));
    super::free_roam::patrol(&mut world, &mut renderer, Vec3::new(2.0, 0.0, 160.0));
    // The patrol fixture pushes unnumbered cars. The manager identifies transfers by their world entity id.
    for mut car in std::mem::take(&mut world.cars) {
        for _ in 0..(unseen * 60.0) as usize {
            car.note_views(1.0 / 60.0, |_, _| false);
        }
        world.admit(car);
    }
    world
}

fn retry_lottery(world: &mut TrafficWorld) -> usize {
    for _ in 0..6 {
        match build(world, Cause::Lottery) {
            Ok(placed) => return placed,
            Err(error) => assert_eq!(error, "waiting for roadblock cars"),
        }
    }
    panic!("a roadblock should have enough cars by now");
}

#[test]
fn the_lottery_keeps_loading_cars_between_retries_and_uses_spares_first() {
    let mut world = chase(1);
    for _ in 0..3 {
        assert_eq!(build(&mut world, Cause::Lottery).unwrap_err(), "waiting for roadblock cars");
        assert!(world.cars.is_empty());
    }
    assert_eq!(build(&mut world, Cause::Lottery).unwrap(), 2);
    world.cars.clear();
    run(&mut world, 0.6, -150.0);
    // Two of the four requests were left over. Add a third, as if a patrol had retired.
    world.roadblocks.reserve.retire("copx".into());
    assert_eq!(build(&mut world, Cause::Lottery).unwrap(), 2);
    world.roadblocks.end_chase();
    assert_eq!(build(&mut world, Cause::Lottery).unwrap_err(), "waiting for roadblock cars");
}

#[test]
fn the_first_loading_model_holds_the_request_until_it_arrives() {
    let mut world = chase(1);
    world.pursuit.as_mut().unwrap().rows[0].cops = vec![
        CopRecord { name: "copx".into(), count: 0, chance: 100 },
        CopRecord { name: "copheli".into(), count: 5, chance: 100 },
        CopRecord { name: "copy".into(), count: 2, chance: 0 },
    ];
    world.take_model_requests();
    assert_eq!(build(&mut world, Cause::Lottery).unwrap_err(), "waiting for roadblock cars");
    assert_eq!(world.take_model_requests(), [ModelRequest::Support("copy".into())]);
    let before = world.rng.roadblock.0;
    for _ in 0..5 {
        assert_eq!(build(&mut world, Cause::Lottery).unwrap_err(), "waiting for roadblock cars");
    }
    assert_eq!(world.rng.roadblock.0, before, "the pending model keeps its place");
    let mut renderer = NullBackend::new(Capabilities::baseline("null", GraphicsApi::Vulkan));
    world.add_cop_model(cop_model(&mut renderer, "copy", player()));
    assert_eq!(retry_lottery(&mut world), 2);
    assert!(world.cars.iter().all(|car| car.name.eq_ignore_ascii_case("copy")));
}

#[test]
fn a_lottery_roadblock_takes_a_cop_that_has_been_out_of_view_and_far_away() {
    let mut world = chase_with_far_patrols(6.0);
    let patrol_key = world.cars[0].key();
    let nearer = world.cars[1].key();
    assert_ne!(patrol_key, nearer);
    let before = world.cars.len();
    let placed = retry_lottery(&mut world);
    assert!(!world.cars.iter().any(|car| car.key() == patrol_key), "the patrol was taken for the roadblock");
    assert!(world.cars.iter().any(|car| car.key() == nearer && car.is_patrol()), "the nearer patrol stays");
    assert_eq!(world.cars.len(), before - 1 + placed, "one of the roadblock's cars is the stolen one");
}

#[test]
fn a_cop_seen_a_moment_ago_or_a_console_roadblock_takes_nothing() {
    let mut world = chase_with_far_patrols(2.0);
    let before = world.cars.len();
    let placed = retry_lottery(&mut world);
    assert_eq!(world.cars.len(), before + placed, "a cop out of view for 2 s stays");
    let mut world = chase_with_far_patrols(6.0);
    let before = world.cars.len();
    let placed = build(&mut world, Cause::Console).unwrap();
    assert_eq!(world.cars.len(), before + placed, "the console builds new cars");
}
