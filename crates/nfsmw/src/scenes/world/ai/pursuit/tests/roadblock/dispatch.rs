//! Exercise the live dispatch path at normal and slowed simulation rates.

use super::*;
use crate::scenes::world::drive::STEP;
use crate::scenes::world::props::PropWorld;
use crate::viewer::camera::Lens;

/// One physics tick, with no active bodies. A missing road surface prevents
/// placement. Keep the manager and post-sensing roadblock passes in scene order.
fn tick(world: &mut TrafficWorld, dt: f32) {
    let view = view_at(-150.0);
    let lens = Lens::look_at(view.position - view.forward * 8.0 + Vec3::Z, view.position, 60.0, 0.1, 1.0);
    let collision = CollisionWorld::new(None);
    let surfaces = SurfaceTable::default();
    world.step_delta = dt;
    world.finish_step(support_focus(-150.0), &lens, &lens, &PropWorld::default(), &collision, &surfaces);
    world.update_roadblocks(dt, view, &collision, None, &surfaces);
}

fn pending_block() -> TrafficWorld {
    // At heat nine every eligible lottery roll succeeds. Withhold the models
    // until the first request latches, then let each retry reach layout selection.
    let mut world = chase(9);
    for _ in 0..50 {
        see(&mut world, true);
    }
    let models = std::mem::take(&mut world.cop_models);
    for _ in 0..60 {
        run(&mut world, 0.5, -150.0);
        if world.roadblocks.dispatcher_latched() {
            break;
        }
    }
    assert!(world.roadblocks.dispatcher_latched());
    world.cop_models = models;
    world
}

fn pending_cop() -> TrafficWorld {
    let mut world = chase(5);
    world.pursuit.as_mut().unwrap().spawn_timer = -1.0;
    world.cop_models.clear();
    world
}

#[test]
fn dispatch_attempts_every_second_tick_including_slow_motion() {
    let mut observations = Vec::new();
    for (pace, dt) in [("normal", STEP), ("quarter", STEP / 4.0)] {
        for (kind, mut world) in [("cop", pending_cop()), ("block", pending_block())] {
            // A cop request draws for a missing wave type. A block request
            // reaches a valid site and draws for a layout before ground fails.
            let draw = |w: &TrafficWorld| match kind {
                "cop" => w.rng.police.0,
                _ => w.rng.roadblock.0,
            };
            let mut attempts = Vec::new();
            for step in 1..=16 {
                let before = draw(&world);
                tick(&mut world, dt);
                assert!(world.cars.is_empty());
                if draw(&world) != before {
                    attempts.push(step);
                }
                if step >= 2 {
                    assert!(world.cop_request_pending(), "a missed request stays pending between runs");
                }
            }
            let gaps: Vec<_> = attempts.windows(2).map(|p| (p[1] - p[0]) as f32 * dt * 1000.0).collect();
            println!("dispatch-sample {}", serde_json::json!({"kind":kind,"pace":pace,"retry_sim_ms":gaps}));
            observations.push((kind, pace, attempts));
        }
    }
    for (kind, pace, attempts) in observations {
        assert_eq!(attempts, [2, 4, 6, 8, 10, 12, 14, 16], "{kind} at {pace} speed");
    }
}

#[test]
fn dispatch_backup_uses_accumulated_game_time_and_holds_between_decisions() {
    let mut world = pending_cop();
    let backup = BackupRow { call_timer: 90.0, ..Default::default() };
    world.pursuit.as_mut().unwrap().set_backups(vec![backup]);
    for _ in 0..3 {
        tick(&mut world, STEP);
        assert_eq!(world.backup_eta(), None);
    }
    tick(&mut world, STEP);
    let called = 90.0 - 4.0 * STEP;
    assert_eq!(world.backup_eta(), Some(called));
    for dt in [STEP, STEP / 2.0, STEP / 4.0] {
        tick(&mut world, dt);
        assert_eq!(world.backup_eta(), Some(called));
    }
    tick(&mut world, STEP / 4.0);
    assert_eq!(world.backup_eta(), Some(called - 2.0 * STEP));
}

#[test]
fn dispatch_skips_lottery_draws_while_the_chase_is_too_young() {
    let mut world = pending_cop();
    let before = world.rng.roadblock.0;
    for _ in 0..12 {
        tick(&mut world, STEP);
    }
    assert_eq!(world.rng.roadblock.0, before);
}

#[test]
fn roadblock_contact_reaches_sight_on_the_fourth_slow_tick() {
    let mut world = chase(5);
    build(&mut world, Cause::Console).unwrap();
    let collision = CollisionWorld::new(None);
    world.player_position = Some(Vec3::new(0.0, 0.0, 60.0));
    for tick in 1..=4 {
        world.tick_pursuit(STEP * 0.25, support_focus(60.0), &collision, &SurfaceTable::default());
        world.update_sight(STEP * 0.25, &|_, _| None);
        assert_eq!(world.roadblocks.sees_player(), tick == 4);
        assert_eq!(world.police.observed_ground_age(), Some(if tick == 4 { 0.0 } else { f32::INFINITY }));
    }
}

#[test]
fn dispatch_waits_for_a_strictly_negative_spawn_delay() {
    let mut world = pending_cop();
    world.pursuit.as_mut().unwrap().spawn_timer = 4.0 * STEP;
    for _ in 0..7 {
        tick(&mut world, STEP);
        assert!(!world.cop_request_pending());
    }
    assert_eq!(world.pursuit.as_ref().unwrap().spawn_timer, 0.0);
    tick(&mut world, STEP);
    assert!(world.cop_request_pending());
}

#[test]
fn another_chase_keeps_the_manager_phase_but_has_its_own_decision_clock() {
    let mut world = pending_cop();
    tick(&mut world, STEP);
    world.stop_pursuit();
    world.start_pursuit(5, vec![wave()], player());
    world.pursuit.as_mut().unwrap().spawn_timer = -1.0;
    tick(&mut world, STEP);
    assert!(world.cop_request_pending(), "the second global tick belongs to the manager");
    tick(&mut world, STEP);
    tick(&mut world, STEP);
    assert!(world.backup_eta().is_none(), "the new chase has only seen three ticks");
    tick(&mut world, STEP);
    assert!(world.backup_eta().is_some(), "a pursuit decision can fall between manager runs");
}
