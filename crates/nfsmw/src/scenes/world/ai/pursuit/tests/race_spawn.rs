//! A chase's cops while a race with a course runs: on the course ahead of the target, facing the way it runs
//! (`docs/specs/ai-pursuit-cops.md` section 3.5).

use blackbox_race::Gate;
use blackbox_roads::Goal;

use super::free_roam::renderer;
use super::*;
use crate::scenes::world::ai::PursuitContext;

/// A 2 km road along z with a cop model `copx`, and a race from its south end to its north end.
fn race_world(context: PursuitContext) -> TrafficWorld {
    let mut world = TrafficWorld::new(straight_road(1000.0));
    world.add_cop_model(cop_model(&mut renderer(), "copx", player()));
    let start = Goal { position: Vec3::new(0.0, 0.0, -900.0), forward: Vec3::Z };
    let finish = Gate::new(Vec3::new(0.0, 0.0, 900.0), Vec3::Z, Vec3::Y, [2.0, 20.0, 10.0]);
    let route = world.build_race_route(start, &[finish], &[]);
    assert!(!route.steps.is_empty(), "the course is on the road");
    world.set_race_roads(Some(&route), []);
    world.police.set_pursuit_context(context);
    world
}

fn racing() -> PursuitContext {
    PursuitContext { racing: true, ..Default::default() }
}

fn target(x: f32, z: f32, forward: Vec2) -> Focus {
    let body = Body {
        position: Vec3::new(x, 0.0, z),
        velocity: Vec3::new(0.0, 0.0, 30.0 * forward.y),
        forward,
        half_width: 1.0,
        half_length: 2.0,
    };
    Focus { position: [z, x], heading: 0.0, speed: 30.0, body: Some(body) }
}

#[test]
fn a_race_puts_the_chase_cop_230_m_up_the_course_facing_on() {
    let world = race_world(racing());
    assert!(world.race_places_cops());
    for forward in [Vec2::Y, Vec2::NEG_Y] {
        let body = target(2.0, -200.0, forward).body.unwrap();
        let nav = world.race_spawn_cursor(&body).expect("the target is on the course");
        assert!((nav.position.z - 30.0).abs() < 1.0, "230 m ahead along the course: {:?}", nav.position);
        assert!(nav.forward.dot(Vec3::Z) > 0.9, "the cop faces the way the course runs, target facing {forward:?}");
    }
}

#[test]
fn a_target_off_the_course_gets_no_race_cop_and_no_other_placement() {
    let mut world = race_world(racing());
    let focus = target(100.0, -200.0, Vec2::Y);
    assert!(world.race_spawn_cursor(&focus.body.unwrap()).is_none());
    let (collision, surfaces) = (floor(), SurfaceTable::default());
    let placed = (0..20)
        .any(|_| world.spawn_chase_cop("copx", focus, focus.body.unwrap().position, player(), &collision, &surfaces));
    assert!(!placed, "the race rule has no fallback disc");
    assert!(world.cars.is_empty());
}

#[test]
fn the_race_cop_stands_at_rest_on_the_course_ahead_of_the_target() {
    let mut world = race_world(racing());
    let focus = target(2.0, -200.0, Vec2::Y);
    world.player_position = Some(focus.body.unwrap().position);
    let (collision, surfaces) = (floor(), SurfaceTable::default());
    assert!(world.spawn_chase_cop("copx", focus, focus.body.unwrap().position, player(), &collision, &surfaces));
    let cop = world.cars.iter().find(|car| car.is_cop()).expect("a cop stands");
    let at = cop.physics_position();
    assert!((at.z - 30.0).abs() < 3.0, "on the course 230 m ahead: {at:?}");
    assert!(cop.avoidable().forward.y > 0.9, "facing up the course, away from the target");
    assert!(cop.avoidable().velocity.length() < 0.5, "at rest");
}

#[test]
fn pursuit_events_and_free_roam_keep_their_own_placements() {
    for context in [
        PursuitContext::default(),
        PursuitContext { pursuit_event: true, ..racing() },
        PursuitContext { challenge: true, ..racing() },
        PursuitContext { final_pursuit: true, ..racing() },
    ] {
        assert!(!race_world(context).race_places_cops(), "{context:?}");
    }
    let mut world = race_world(racing());
    world.set_race_roads(None, []);
    assert!(!world.race_places_cops(), "a race without a course");
}
