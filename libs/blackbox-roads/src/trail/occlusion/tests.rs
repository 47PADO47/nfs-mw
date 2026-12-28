use super::*;

#[test]
fn bend_projection_uses_car_to_apex_and_cursor_to_apex_vectors() {
    for sign in [-1.0, 1.0] {
        let car = Vec2::ZERO;
        let apex = Vec2::new(0.0, 10.0);
        let cursor = Vec2::new(sign * 10.0, 20.0);
        let body = Body {
            position: Vec3::ZERO,
            velocity: Vec3::Z * 60.0,
            forward: Vec2::Y,
            half_width: 1.0,
            half_length: 2.0,
        };
        let cookie = Cookie::new(Vec3::ZERO, Vec2::new(-10.0, 0.0), Vec2::new(10.0, 0.0), 0.0, 0);
        let occlusion = Occlusion {
            current: cookie,
            current_index: 0,
            out_of_bounds: 0.0,
            road: sign as i8,
            avoidable: 0,
            from_behind: false,
            apex: Vec3::new(0.0, 0.0, 10.0),
            apex_width: 20.0,
            position: Vec3::ZERO,
            trail_speed: 0.0,
            closing_speed: 0.0,
        };
        let result = aim_point(car, apex, cursor, &occlusion, &body);
        let expected = Vec3::new(-sign * 3.535_534, 0.0, 11.464_466);
        assert!(result.distance(expected) < 1e-4, "{result:?} != {expected:?}");
    }
}

fn section(z: f32, left: f32, right: f32) -> Cookie {
    Cookie::new(Vec3::new((left + right) * 0.5, 0.0, z), Vec2::new(left, z), Vec2::new(right, z), 0.0, 0)
}

#[test]
fn a_short_trail_cannot_turn_a_passed_section_into_a_blocker() {
    let mut trail = Trail::default();
    trail.record(section(1.0, -0.5, 0.5), 0.0);
    let car =
        Body { position: Vec3::Z * 3.0, velocity: Vec3::Z * 10.0, forward: Vec2::Y, half_width: 1.0, half_length: 2.0 };
    let cursor = Vec3::new(1.0, 0.0, 4.0);
    let o = update_occluded_position(&trail, &car, cursor, Vec3::Z, [] as [Body; 0], true, 1.0).unwrap();
    assert_eq!(o.current.centre, car.position);
    assert!(!o.occluded());
    assert_eq!(o.position, cursor);
}

#[test]
fn offsets_blend_in_the_opposite_direction_from_the_section_points() {
    let sections = [section(0.0, -1.0, 1.0), section(4.0, -3.0, 3.0)];
    let current = blend(&sections, 0, Vec2::Y);
    assert_eq!(current.left, Vec2::new(-1.5, 1.0));
    assert_eq!((current.left_offset, current.right_offset), (-2.5, 2.5));
}

#[test]
fn the_road_beside_a_car_keeps_its_own_height_on_a_crest() {
    let mut trail = Trail::default();
    assert_eq!(trail.beside(Vec3::ZERO), None);
    // Ten metres of climb that flatten out: a line from the first section to the last runs under the road.
    for (z, y) in [(0.0, 0.0), (10.0, 6.0), (20.0, 9.0), (30.0, 10.0)] {
        let mut cookie = section(z, -1.0, 1.0);
        cookie.centre.y = y;
        trail.record(cookie, 0.0);
    }
    let height = |z: f32| trail.beside(Vec3::new(0.5, -40.0, z)).unwrap().centre.y;
    assert_eq!(height(5.0), 3.0);
    assert_eq!(height(15.0), 7.5, "the height of the car itself plays no part");
    assert_eq!(height(-5.0), 0.0, "before the first section");
    assert_eq!(height(40.0), 10.0, "beyond the last one");
}

#[test]
fn the_current_section_tracks_ring_eviction_and_reversal() {
    let mut trail = Trail::default();
    for i in 0..super::super::CAPACITY {
        trail.record(section(i as f32, -1.0, 1.0), 0.0);
    }
    trail.current_index = 3;
    trail.record(section(35.0, -1.0, 1.0), 0.0);
    assert_eq!(trail.cookies()[trail.current_index].centre.z, 3.0);
    trail.record(section(30.0, -1.0, 1.0), 0.0);
    assert_eq!(trail.current_index, 0);
    assert_eq!(trail.len(), 1);
}

#[test]
fn traffic_parity_broadside_blocker_matches_the_pc_lane_sweep() {
    // See traffic-driving-parity provenance for the isolated PC inputs and outputs.
    let mut trail = Trail::default();
    for z in 0..=30 {
        trail.record(section(z as f32, -0.45, 0.45), 0.0);
    }
    let cursor = Vec3::Z * 30.0;
    for (z, speed, previous, first) in
        [(0.0, 10.0, 0, 5.0), (6.0, 15.0, 0, 11.0), (4.0, 10.0, 9, 9.0), (28.0, 5.0, 0, 31.0)]
    {
        trail.current_index = previous;
        let car = Body {
            position: Vec3::Z * z,
            velocity: Vec3::Z * speed,
            forward: Vec2::Y,
            half_width: 0.9,
            half_length: 2.2,
        };
        for (x, side) in [(-5.0, 0), (-1.5, -1), (0.0, -1), (1.5, 1), (5.0, 0)] {
            for (distance, cut) in [(14.0, 8.0_f32), (22.0, 16.0), (28.0, 22.0)] {
                let other = Body {
                    position: Vec3::new(x, 0.0, distance),
                    velocity: Vec3::ZERO,
                    forward: Vec2::X,
                    half_width: 1.0,
                    half_length: 2.35,
                };
                let o = update_occluded_position(&trail, &car, cursor, Vec3::Z, [other], true, 0.9).unwrap();
                assert_eq!(o.current_index, previous.max(z as usize));
                assert!(!o.from_behind);
                if side == 0 || first > cursor.z {
                    assert!(!o.occluded(), "clear lane at z={z}, other={other:?}");
                    assert_eq!(o.position, cursor);
                    continue;
                }
                assert_eq!(o.avoidable, side, "z={z}, other={other:?}");
                let apex = Vec3::new(-0.35 * f32::from(side), 0.0, cut.max(first));
                assert!(o.apex.distance(apex) < 0.001, "z={z}, other={other:?}, result={o:?}");
                assert!((o.position.x + 0.45 * f32::from(side)).abs() < 0.001);
                assert!((o.position.z - apex.z).abs() < 0.004);
            }
        }
    }
}

#[test]
fn visible_cursor_clears_an_intermediate_centre_outside_the_limits() {
    let sections = [section(3.0, -1.0, 1.0), section(6.0, -1.0, 8.0)];
    assert_eq!(sweep(&sections, Vec2::ZERO, Vec3::Z * 10.0), None);
}

#[test]
fn crossing_limits_stop_before_a_cursor_on_the_opposite_side() {
    let sections = [section(3.0, -1.0, 1.0), section(6.0, 4.0, 8.0)];
    let result = sweep(&sections, Vec2::ZERO, Vec3::new(-8.0, 0.0, 12.0));
    assert_eq!(result, Some((1, Vec2::new(1.0, 3.0), 0)));
}

#[test]
fn obstruction_uses_the_limiting_section_height_and_the_speed_toward_the_target() {
    let mut trail = Trail::default();
    let mut first = section(3.0, -1.0, 1.0);
    first.centre.y = 5.0;
    trail.record(first, 0.0);
    trail.record(section(6.0, 4.0, 8.0), 0.0);
    let me =
        Body { position: Vec3::ZERO, velocity: Vec3::X * 5.0, forward: Vec2::Y, half_width: 0.9, half_length: 2.0 };
    let o =
        update_occluded_position(&trail, &me, Vec3::new(7.0, 8.0, 9.0), Vec3::Z, [] as [Body; 0], false, 0.9).unwrap();
    assert_eq!(o.apex.y, 5.0);
    assert_eq!(o.position.y, 5.0);
    assert!((o.speed_along_aim(&me) - 5.0 * xz(o.position).normalize().x).abs() < 1e-5);
}
