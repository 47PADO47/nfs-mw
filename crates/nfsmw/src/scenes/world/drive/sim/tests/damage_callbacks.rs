//! Fast sliding must not bypass the original normal-speed damage gate.

use super::*;

#[test]
fn drag_crash_uses_the_cars_speed_loss_on_each_side_of_a_real_pair() {
    for reverse in [false, true] {
        let (mut fast, mut slow) = (sim(), sim());
        let distance = fast.body().dimension().z + slow.body().dimension().z - 0.1;
        fast.body_mut().place(Vec3::ZERO, Quat::IDENTITY);
        slow.body_mut().place(Vec3::Z * distance, Quat::IDENTITY);
        fast.body_mut().linear_velocity = Vec3::Z * 75.0;
        slow.body_mut().linear_velocity = Vec3::Z * 10.0;
        let hit = match reverse {
            true => slow.collide_with(&mut fast),
            false => fast.collide_with(&mut slow),
        };
        assert!(hit.is_some());
        assert!(fast.drag_crash(), "rear-end hit, reversed order {reverse}: {:?}", fast.body().linear_velocity);
        assert!(!slow.drag_crash(), "the car pushed forward does not lose speed");
        fast.step(&DriveInput::default(), &NoGround, None);
        assert!(!fast.drag_crash(), "the next tick has no collision");
    }
}

#[test]
fn drag_crash_remembers_a_wall_response_without_the_visual_damage_system() {
    let collision = super::contact_order::nearby_wall();
    let mut props = PropWorld::default();
    let mut car = sim();
    // End body integration half a metre from the origin, as in the nearby-wall fixture.
    car.body_mut().place(Vec3::Z * (0.5 - 75.0 * FIXED_STEP), Quat::IDENTITY);
    car.body_mut().linear_velocity = Vec3::Z * 75.0;
    let impact = car.step(&DriveInput::default(), &NoGround, Some((&collision, &mut props)));
    assert!(impact.rigid > 0);
    assert!(car.drag_crash(), "wall hit: {:?}", car.body().linear_velocity);
}

#[test]
fn drag_crash_excludes_a_hard_ground_landing() {
    let mut car = sim();
    let speed = 75.0;
    // Land on one corner directly below the mass centre so the reaction removes linear speed.
    let corner = -(car.body().dimension() + car.body().spec().collision_box_pad);
    let rotation = Quat::from_rotation_arc((corner - car.body().cog()).normalize(), Vec3::NEG_Y);
    let height = speed * FIXED_STEP - (rotation * corner).y - 0.1;
    car.body_mut().place(Vec3::Y * height, rotation);
    car.body_mut().linear_velocity = Vec3::NEG_Y * speed;
    let impact = car.step(&DriveInput::default(), &FlatGround::new(0.0), None);
    assert!(!impact.damage.is_empty(), "the ground must have produced a damage callback");
    let after = car.body().linear_velocity.length();
    assert!(speed - after > 18.0, "the landing must cost speed, got {after} m/s");
    assert!(!car.drag_crash());
}

#[test]
fn native_pair_damage_reports_normal_closing_independently_of_fast_sliding() {
    for reverse in [false, true] {
        let (mut a, mut b) = (sim(), sim());
        let distance = a.body().dimension().z + b.body().dimension().z - 0.1;
        a.body_mut().place(Vec3::ZERO, Quat::IDENTITY);
        b.body_mut().place(Vec3::Z * distance, Quat::IDENTITY);
        a.body_mut().linear_velocity = Vec3::new(30.0, 0.0, 0.5);
        let hit = match reverse {
            true => b.collide_with(&mut a),
            false => a.collide_with(&mut b),
        }
        .expect("the shallow approaching contact must still resolve physically");
        assert!(hit.impulse > 0.0);
        for damage in hit.damage {
            assert!((damage.closing_speed - 0.5).abs() < 1e-5, "{damage:?}");
            assert!(damage.closing_speed < 1.0, "sliding does not make the damage callback eligible");
        }
    }
}
