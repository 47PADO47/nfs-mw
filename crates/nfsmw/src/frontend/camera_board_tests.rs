use glam::Vec4Swizzles;

use super::super::camera_pose::SAFE_HOUSE;
use super::*;

const STEP: f32 = 1.0 / 60.0;

fn run(walk: &mut BoardWalk, seconds: f32) {
    (0..(seconds / STEP) as usize).for_each(|_| walk.advance(STEP));
}

/// Where a place of the room shows in the board's picture, each way from -1 to 1.
fn seen(at: Vec3, aspect: f32) -> glam::Vec2 {
    let pose = board_pose(aspect);
    let ahead = pose.lens(aspect).view * room_to_stage(at).extend(1.0);
    let tall = (pose.fov_y().to_radians() / 2.0).tan();
    ahead.xy() / -ahead.z / glam::Vec2::new(tall * aspect, tall)
}

#[test]
fn the_writing_stands_whole_beside_the_menu_in_every_window() {
    for aspect in [16.0 / 10.0, 16.0 / 9.0, 21.0 / 9.0, 32.0 / 9.0] {
        let menu = 2.0 * MENU_WIDTH / (480.0 * aspect) - 1.0;
        for (side, up) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
            let corner = Vec3::new(WALL_X, MIDDLE[0] + side * WRITING[0] / 2.0, MIDDLE[1] + up * WRITING[1] / 2.0);
            let at = seen(corner, aspect);
            assert!(at.x > menu - 0.05 && at.x < 1.0 && at.y.abs() < 1.0, "{aspect}: {corner} at {at}");
        }
    }
}

#[test]
fn a_quick_scroll_past_the_row_moves_nothing() {
    let mut walk = BoardWalk::default();
    walk.want(true, false);
    run(&mut walk, 0.15);
    walk.want(false, false);
    run(&mut walk, 0.5);
    assert_eq!(walk.pose(SAFE_HOUSE, 1.78), SAFE_HOUSE);
}

#[test]
fn the_camera_goes_there_and_back_without_a_jump() {
    let mut walk = BoardWalk::default();
    let mut last = SAFE_HOUSE.eye();
    let mut steps = |walk: &mut BoardWalk, seconds: f32| {
        for _ in 0..(seconds / STEP) as usize {
            walk.advance(STEP);
            let eye = walk.pose(SAFE_HOUSE, 1.78).eye();
            assert!(eye.distance(last) < 0.6, "{last} to {eye}");
            last = eye;
        }
        last
    };
    walk.want(true, false);
    steps(&mut walk, 0.7);
    // Turned round halfway.
    walk.want(false, false);
    steps(&mut walk, 0.2);
    walk.want(true, false);
    let there = steps(&mut walk, 4.0);
    assert!(there.distance(board_pose(1.78).eye()) < 0.01, "{there}");
    walk.want(false, false);
    let back = steps(&mut walk, 4.0);
    assert!(back.distance(SAFE_HOUSE.eye()) < 0.01, "{back}");
}

#[test]
fn the_way_there_keeps_clear_of_the_car() {
    // The longest and widest cars there are: 5.6 m by 2.3 m, along the room's x where the car stands.
    let mut walk = BoardWalk::default();
    walk.want(true, false);
    let room = Mat3::from_rotation_z(-Stage::SafeHouse.room_yaw().to_radians());
    for _ in 0..240 {
        walk.advance(STEP);
        let eye = room * walk.pose(SAFE_HOUSE, 1.78).eye();
        assert!(eye.x.abs() > 2.8 || eye.y.abs() > 1.15 + 0.3, "{eye}");
    }
}

#[test]
fn the_lamp_is_only_lit_at_the_board() {
    let mut walk = BoardWalk::default();
    assert!(walk.lamp().is_none());
    walk.want(true, true);
    let lamp = walk.lamp().unwrap();
    assert!(lamp.valid());
    // Every corner of the writing is inside its cone and its reach.
    for (side, up) in [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)] {
        let corner = Vec3::new(WALL_X, MIDDLE[0] + side * WRITING[0] / 2.0, MIDDLE[1] + up * WRITING[1] / 2.0);
        let ray = room_to_stage(corner) - Vec3::from_array(lamp.position);
        assert!(ray.length() < 0.7 * lamp.range);
        assert!(ray.normalize().dot(Vec3::from_array(lamp.direction)) > lamp.outer_cos + 0.05, "{corner}");
    }
    walk.want(false, true);
    assert!(walk.lamp().is_none());
}
