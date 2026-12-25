//! Actual resolved single-box contacts isolate health/event adapters from the detailed-shape matrix.
use super::*;
use crate::scenes::world::ai::collide::DriverClass;
use crate::scenes::world::events::DamageHit;
use nfsmw_data::car::physics::DAMAGE_ZONES;

const TYPES: [&str; 11] = [
    "copmidsize",
    "copghost",
    "copgto",
    "copgtoghost",
    "copsport",
    "copsportghost",
    "copsporthench",
    "copsuv",
    "copsuvl",
    "copsuvpatrol",
    "copcross",
];

fn one_contact(world: &mut TrafficWorld, striker: &mut CarSim, speed: f32, side: bool) -> DamageHit {
    let at = Vec3::Y * 10.0;
    let cop = world.cars[0].sims_mut().0;
    cop.body_mut().place(at, Quat::IDENTITY);
    cop.body_mut().linear_velocity = Vec3::ZERO;
    cop.body_mut().angular_velocity = Vec3::ZERO;
    let axis = if side { Vec3::X } else { Vec3::Z };
    let cop_half = if side { cop.half_dimensions().x } else { cop.half_dimensions().z };
    let heading = if side { -std::f32::consts::FRAC_PI_2 } else { std::f32::consts::PI };
    let separation = cop_half + striker.half_dimensions().z - 0.05;
    striker.body_mut().place(at + axis * separation, Quat::from_rotation_y(heading));
    striker.body_mut().linear_velocity = -axis * speed;
    striker.body_mut().angular_velocity = Vec3::ZERO;
    world.set_damage_view(at);
    world.collide(Some(striker));
    let events = world.cars[0].sims_mut().0.events.as_mut().unwrap();
    let callbacks = events.pending_hits();
    assert_eq!(callbacks.len(), 1, "dedicated geometry=None box fixture has one physical callback");
    let hit = callbacks[0];
    assert!(hit.other.player && hit.other.vehicle);
    assert!(hit.force > 0.0 && hit.force.is_finite());
    events.tick(0.0);
    hit
}

#[test]
#[ignore = "requires installed cop physics, damage records and sequences"]
fn installed_cop_health_zone_mapping_disables_lamps_without_forcing_all_visual_zones() {
    let (_dir, data) = data();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    for name in TYPES {
        let physics = data.car(name).unwrap();
        let spec = physics.events.as_ref().unwrap().clone();
        // This fixture uses installed mass/damage/rules, with one box instead of the detailed shape set.
        let mut model = cop_model(&mut renderer, name, player());
        model.model.physics = physics;
        model.model.physics.geometry = None;
        let mut world = TrafficWorld::new(cop_road());
        world.add_cop_model(model);
        spawn(&mut world, name);
        let mut striker_physics = data.car("bmwm3gtr").unwrap();
        striker_physics.geometry = None;
        let mut striker = CarSim::new(striker_physics, [0.3; 4]);
        for side in [false, true] {
            if side {
                world.cars.clear();
                spawn(&mut world, name);
            }
            // Calibrate one admitted physical callback; the low force remains below every cop health threshold.
            let probe = one_contact(&mut world, &mut striker, 1.01, side);
            let zone = probe.zone();
            assert_eq!(zone, if side { 3 } else { 0 });
            assert_eq!(world.cars[0].cop_damage(), 0.0);
            let scale = spec.hit_point_scale[zone];
            let force_per_speed = probe.force / 1.01;
            let partial_scaled = (spec.hit_points * 0.2).max(spec.hit_point_threshold * 1.1);
            let speed = partial_scaled * spec.strength / scale / force_per_speed;
            let partial = one_contact(&mut world, &mut striker, speed, side);
            let expected = partial.force / spec.strength * scale / spec.hit_points;
            assert!((world.cars[0].cop_damage() - expected).abs() < 0.0001, "{name} {zone} actual callback health");
            assert!(expected > 0.0 && expected < 1.0);
            assert!(!world.cars[0].is_wrecked());
            assert_eq!(
                world.cars[0].sims_mut().0.lamp_damage() & 7,
                0,
                "partial health does not invent broken headlamps"
            );
            let lethal_speed = spec.hit_points * 1.2 * spec.strength / scale / force_per_speed;
            one_contact(&mut world, &mut striker, lethal_speed, side);
            assert!(world.cars[0].is_wrecked(), "{name} lethal physical callback");
            assert_eq!(world.cars[0].sims_mut().0.lamp_damage(), u32::MAX);
            assert!(!world.cars[0].is_live_police() && !world.cars[0].emergency_lights());
            let levels = *world.cars[0].sims_mut().0.events.as_ref().unwrap().source_levels();
            assert!(levels[zone] > 0 && levels[zone] <= 2);
            assert!(
                levels.iter().enumerate().all(|(i, &level)| i == zone || level == 0),
                "{name}: ordinary lethal contact must not fill all zones: {levels:?}"
            );
            assert!(world.cars[0].take_wreck());
            assert!(!world.cars[0].take_wreck());
            let damage = world.cars[0].cop_damage();
            one_contact(&mut world, &mut striker, lethal_speed, side);
            assert_eq!(world.cars[0].cop_damage(), damage, "retired bodies do not accumulate more health damage");
            assert!(!world.cars[0].take_wreck());
            world.cars[0].sims_mut().0.events.as_mut().unwrap().repair_lights();
            assert_eq!(world.cars[0].sims_mut().0.lamp_damage(), 0, "logical lamp reset only");
            assert!(world.cars[0].is_wrecked(), "lamp reset must not claim to repair cop health");
            eprintln!("{name}: {} partial={expected:.4} lethal={damage:.4} visual={levels:?}", DAMAGE_ZONES[zone]);
        }
        world.cars.clear();
        spawn(&mut world, name);
        assert_eq!(world.cars[0].cop_damage(), 0.0, "a newly spawned life has no retained health");
        assert_eq!(world.cars[0].sims_mut().0.lamp_damage(), 0);
        assert!(world.cars[0].destroy_by_breaker());
        assert_eq!(world.cars[0].sims_mut().0.events.as_ref().unwrap().source_levels(), &[6; 10]);
        assert_eq!(world.cars[0].sims_mut().0.lamp_damage(), u32::MAX);
    }
}

#[test]
#[ignore = "requires installed cop damage data"]
fn installed_exact_health_boundary_disables_lamps_and_counts_the_wreck_once() {
    let (_dir, data) = data();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    let mut model = cop_model(&mut renderer, "copmidsize", player());
    model.model.physics = data.car("copmidsize").unwrap();
    model.model.physics.geometry = None;
    let mut world = TrafficWorld::new(cop_road());
    world.add_cop_model(model);
    spawn(&mut world, "copmidsize");
    let mut player_physics = data.car("bmwm3gtr").unwrap();
    player_physics.geometry = None;
    let mut striker = CarSim::new(player_physics, [0.3; 4]);
    let mut hit = one_contact(&mut world, &mut striker, 1.01, true);
    let spec = world.cars[0].sims_mut().0.events.as_ref().unwrap().spec().clone();
    // Exact-boundary diagnostic changes only final callback force; the physical matrix above never does this.
    hit.force = spec.strength * spec.hit_points / spec.hit_point_scale[hit.zone()];
    world.cars[0].sims_mut().0.events.as_mut().unwrap().hit(hit);
    world.cars[0].on_hit(hit.force * 0.5, true, DriverClass::Human, hit.closing_speed, hit, 0.0);
    world.cars[0].sims_mut().0.events.as_mut().unwrap().tick(0.0);
    assert_eq!(world.cars[0].cop_damage(), 1.0);
    assert!(world.cars[0].is_wrecked());
    assert_eq!(world.cars[0].sims_mut().0.lamp_damage(), u32::MAX);
    assert!(world.cars[0].take_wreck(), "the pursuit counts the disabled car at exactly one");
    world.cars[0].on_hit(hit.force * 0.5, true, DriverClass::Human, hit.closing_speed, hit, 0.0);
    assert!(!world.cars[0].take_wreck(), "a second impact must not pay again");
    assert!(world.cars[0].sims_mut().0.events.as_ref().unwrap().source_levels().iter().all(|&level| level <= 2));
}

/// Each ram re-stages the pair. Heat selects the wave and reward, not a second health multiplier.
#[test]
#[ignore = "needs installed police physics, damage and bounty records"]
fn installed_repeated_side_hits_keep_the_same_health_at_low_and_high_heat() {
    let (_, data) = data();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    let table = nfsmw_data::pursuit::rep_table(data.database());
    for name in TYPES {
        let mut results = Vec::new();
        for heat in [1, 5] {
            let mut world = TrafficWorld::new(cop_road());
            world.load_data(data.database(), None);
            let mut model = cop_model(&mut renderer, name, player());
            model.model.physics = data.car(name).unwrap();
            world.add_cop_model(model);
            world.start_pursuit(heat, nfsmw_data::pursuit::heat_rows(data.database()), player());
            spawn(&mut world, name);
            let mut damage = Vec::new();
            for _ in 0..16 {
                let mut striker = CarSim::new(data.car("bmwm3gtre46").unwrap(), [0.3; 4]);
                ram(&mut world, &mut striker, 50.0);
                let car = &mut world.cars[0];
                damage.push(car.cop_damage());
                if car.is_wrecked() {
                    assert!(car.take_wreck());
                    assert!(!car.take_wreck());
                    break;
                }
                if car.cop_damage() == 0.0 {
                    break;
                }
            }
            eprintln!("{name} heat {heat} points {} side 50 m/s {damage:?}", table.destroy_points(name, heat));
            // The same staged PC contacts give these hit counts when their damage is accumulated.
            let expected = match name {
                "copcross" => None,
                "copmidsize" => Some(1),
                "copghost" | "copgto" | "copgtoghost" => Some(2),
                "copsuv" => Some(4),
                _ => Some(3),
            };
            assert_eq!(world.cars[0].is_wrecked().then_some(damage.len()), expected, "{name}");
            if expected.is_none() {
                assert_eq!(damage, [0.0], "{name}");
            }
            results.push(damage);
        }
        assert_eq!(results[0], results[1], "{name}");
    }
}

#[test]
#[ignore = "needs installed police bounty, damage and wave records"]
fn installed_roadblock_breaker_pays_the_combo_and_a_later_arrival_once() {
    let (_, data) = data();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native());
    for (size, combined) in [(3, 1500), (4, 2250)] {
        let mut world = TrafficWorld::new(cop_road());
        world.load_data(data.database(), None);
        let mut model = cop_model(&mut renderer, "copmidsize", player());
        model.model.physics = data.car("copmidsize").unwrap();
        world.add_cop_model(model);
        world.start_pursuit(1, nfsmw_data::pursuit::heat_rows(data.database()), player());
        // Assemble the line separately so reinforcement spacing does not reject a fixed formation.
        let mut line = Vec::new();
        for index in 0..size {
            spawn(&mut world, "copmidsize");
            let mut car = world.cars.pop().unwrap();
            car.set_roadblock();
            let offset = index as f32 - (size - 1) as f32 * 0.5;
            car.sims_mut().0.body_mut().position.x += offset * 5.0;
            line.push(car);
        }
        let centre = (line[0].physics_position() + line.last().unwrap().physics_position()) * 0.5;
        world.cars = line;
        world.breaker_stops(vec![crate::scenes::world::props::scenery::StopArea {
            position: centre + Vec3::Y * 27.0,
            radius: 16.0,
            duration: 5.0,
            gas_station: false,
        }]);
        let mut props = PropWorld::default();
        world.step(focus(), &floor(), &mut props, &data.surfaces);
        assert_eq!(world.cops_destroyed(), size);
        assert_eq!(world.police.rep_destroyed_points(), combined);
        assert_eq!(world.cops_damaged(), 0);
        world.cars.clear();
        spawn(&mut world, "copmidsize");
        for _ in 0..3 {
            world.step(focus(), &floor(), &mut props, &data.surfaces);
        }
        assert_eq!(world.cops_destroyed(), size + 1);
        assert_eq!(world.police.rep_destroyed_points(), combined + 750);
    }
}
