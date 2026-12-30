use super::*;

fn state(nitrous: bool) -> crate::scenes::world::exhaust::CarState {
    crate::scenes::world::exhaust::CarState {
        to_world: Mat4::from_translation(Vec3::new(20.0, 30.0, 1.0)),
        velocity: Vec3::X * 80.0,
        gear: 3,
        throttle: 1.0,
        exhaust_load: 1.0,
        nitrous,
        bottle: 1.0,
    }
}

fn effect() -> Enhanced {
    Enhanced { enabled: true, texture: Some(TextureHandle::from_raw(1)), ..Default::default() }
}

#[test]
fn flame_roots_follow_the_installed_pipe_axis_without_world_space_gaps() {
    let mut effect = effect();
    effect.step(1.0 / 60.0, &state(true), None);
    let pipe = Mat4::from_rotation_translation(
        glam::Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2),
        Vec3::new(-2.0, 0.5, 0.3),
    );
    let mut volumes = Vec::new();
    assert!(effect.geometry(&[pipe], &mut volumes));
    let volume = &volumes[0];
    let root = volume.to_world.transform_point3(Vec3::NEG_Y * 0.5);
    let tip = volume.to_world.transform_point3(Vec3::Y * 0.5);
    let marker = state(true).to_world * pipe;
    assert!(root.abs_diff_eq(marker.transform_point3(Vec3::ZERO), 1e-5));
    assert!((tip - root).normalize().dot(marker.transform_vector3(Vec3::Z).normalize()) > 0.999);
    assert!(volume.blue);
}

#[test]
fn nitrous_response_is_time_based_and_reset_does_not_leave_a_flame() {
    let mut a = effect();
    let mut b = effect();
    for _ in 0..60 {
        a.step(1.0 / 60.0, &state(true), None);
    }
    for _ in 0..144 {
        b.step(1.0 / 144.0, &state(true), None);
    }
    assert!((a.nitrous - b.nitrous).abs() < 1e-5);
    for _ in 0..30 {
        a.step(1.0 / 60.0, &state(false), None);
    }
    let mut out = Vec::new();
    a.geometry(&[Mat4::IDENTITY], &mut out);
    assert!(out.is_empty());
    b.disconnect();
    b.geometry(&[Mat4::IDENTITY], &mut out);
    assert!(out.is_empty());
}

#[test]
fn selecting_original_falls_back_and_backfire_stays_orange() {
    let mut effect = effect();
    effect.step(0.02, &state(false), Some(crate::garage::BackfireEvent::Pop));
    let mut volumes = Vec::new();
    effect.geometry(&[Mat4::IDENTITY], &mut volumes);
    assert_eq!(volumes.len(), 1);
    assert!(!volumes[0].blue);
    effect.enabled = false;
    assert!(!effect.geometry(&[Mat4::IDENTITY], &mut Vec::new()));
}

#[test]
fn each_ignition_changes_the_flow_seed_without_reseeding_a_held_burst() {
    let mut effect = effect();
    effect.step(0.02, &state(true), None);
    let first = effect.seed;
    for _ in 0..120 {
        effect.step(1.0 / 60.0, &state(true), None);
    }
    assert_eq!(effect.seed, first);
    effect.step(0.02, &state(false), None);
    effect.step(0.02, &state(true), None);
    assert_ne!(effect.seed, first);
    effect.disconnect();
    effect.step(0.02, &state(true), None);
    assert_ne!(effect.seed, first);
}

#[test]
fn nitrous_flow_accelerates_with_vehicle_speed_without_changing_activation() {
    let mut slow = effect();
    let mut fast = effect();
    let mut car = state(true);
    car.velocity = Vec3::ZERO;
    slow.step(0.1, &car, None);
    car.velocity = Vec3::Z * 80.0;
    fast.step(0.1, &car, None);
    assert!(fast.time > slow.time);
    assert_eq!(fast.nitrous, slow.nitrous);
    assert_eq!(fast.seed, slow.seed);
}

#[test]
fn enhanced_appearance_is_independent_and_round_trips_to_saved_settings() {
    use crate::settings::{Partial, Settings, WorldTuning, file, write};
    assert!(Settings::from(Partial::default()).enhanced_exhaust);
    assert!(!Settings::from(file::parse("enhanced_exhaust = false", "test")).enhanced_exhaust);
    let layer = file::parse("enhanced_exhaust = true\nexhaust_flames = true", "test");
    let settings = Settings::from(layer);
    assert!(WorldTuning::from(&settings).enhanced_exhaust);
    let text = write::merge("", &settings.graphics_layer()).unwrap();
    assert_eq!(file::parse(&text, "test").enhanced_exhaust, Some(true));
}

#[test]
fn upward_curl_follows_world_up_and_customization_keeps_the_root_attached() {
    let mut effect = effect();
    let mut car = state(true);
    car.velocity = Vec3::ZERO;
    car.to_world = Mat4::from_rotation_x(0.4);
    effect.step(0.1, &car, None);
    let pipe = Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2);
    let mut volumes = Vec::new();
    effect.geometry(&[pipe], &mut volumes);
    let first = &volumes[0];
    assert_eq!(first.appearance.root_color[3], 0.0, "neutral settings preserve reference shading");
    assert_eq!(first.appearance.tail_color[3], 0.0);
    let up = first.to_world.transform_vector3(first.appearance.bend);
    assert!(up.z > 0.01 && up.x.abs() < 1e-5 && up.y.abs() < 1e-5);
    effect.appearance.curl = 0;
    effect.appearance.response = 0;
    effect.appearance.length = 140;
    effect.appearance.root = [0, 255, 0];
    volumes.clear();
    effect.geometry(&[pipe], &mut volumes);
    assert_eq!(volumes[0].appearance.bend, Vec3::ZERO);
    assert_eq!(volumes[0].appearance.root_tint.x, 0.0);
    assert_eq!(volumes[0].appearance.root_color, [0.0, 1.0, 0.0, 1.0]);
    assert!(volumes[0].to_world.transform_point3(Vec3::NEG_Y * 0.5).abs_diff_eq(Vec3::ZERO, 1e-5));
    effect.appearance.root = [255; 3];
    volumes.clear();
    effect.geometry(&[pipe], &mut volumes);
    assert_eq!(volumes[0].appearance.root_color, [1.0; 4], "white must not inherit the blue reference hue");
}

#[test]
fn garage_preview_emits_without_nitrous_and_stops_when_disabled() {
    let mut effect = effect();
    effect.step(0.1, &state(false), None);
    effect.set_preview(true);
    let mut volumes = Vec::new();
    effect.geometry(&[Mat4::IDENTITY], &mut volumes);
    assert_eq!(effect.nitrous, 0.0);
    assert_eq!(volumes.len(), 1);
    assert!(volumes[0].blue);
    effect.set_preview(false);
    volumes.clear();
    effect.geometry(&[Mat4::IDENTITY], &mut volumes);
    assert!(volumes.is_empty());
}

#[test]
fn shift_dips_then_recovers_during_a_continuous_burn() {
    let mut fx = effect();
    let mut car = state(true);
    let mut advance = |load, dt| {
        car.exhaust_load = load;
        // The presentation clock infers speed from consecutive render poses.
        car.to_world = Mat4::from_translation(car.velocity * dt) * car.to_world;
        fx.step(dt, &car, None);
        fx.advance_visual(dt, car.to_world);
        let mut volumes = Vec::new();
        fx.geometry(&[Mat4::IDENTITY], &mut volumes);
        let jet = &volumes[0];
        (jet.to_world.y_axis.length(), jet.intensity, jet.seed, fx.visual_strength.unwrap())
    };
    let full = advance(1.0, 0.2);
    let shifting = advance(0.0, 0.08);
    let restored = advance(1.0, 0.2);
    let boosted = advance(1.32, 0.1);
    assert!(shifting.0 < full.0 * 0.75 && shifting.1 < full.1 * 0.65);
    // The underlying pressure recovers even though individual pipes still pulse.
    assert!((full.3 - restored.3).abs() < 0.001);
    assert!((full.1 - restored.1).abs() < 0.15 * full.1);
    assert!(boosted.0 > full.0 && boosted.1 > full.1);
    assert_eq!(full.2, boosted.2);
}

#[test]
fn lift_off_remembers_recent_load_only_for_real_bursts() {
    let flash = |load, delay| {
        let mut fx = effect();
        let mut car = state(false);
        car.exhaust_load = load;
        fx.step(0.1, &car, None);
        let mut volumes = Vec::new();
        fx.geometry(&[Mat4::IDENTITY], &mut volumes);
        assert!(volumes.is_empty());
        car.exhaust_load = 0.0;
        car.throttle = 0.0;
        fx.step(delay, &car, Some(crate::garage::BackfireEvent::Pop));
        fx.geometry(&[Mat4::IDENTITY], &mut volumes);
        volumes[0].to_world.y_axis.length()
    };
    let cold = flash(0.0, 0.01);
    assert!(flash(1.2, 0.01) > cold * 1.3);
    assert!(flash(1.2, 1.0) < cold * 1.01);
}

#[test]
fn a_pop_late_in_a_batched_frame_keeps_its_physics_age() {
    let mut fx = effect();
    let mut car = state(false);
    car.throttle = 0.0;
    let dt = 1.0 / 60.0;
    fx.advance_visual(dt, car.to_world);
    for tick in 0..6 {
        let pop = (tick == 4).then_some(crate::garage::BackfireEvent::Pop);
        fx.step(dt, &car, pop);
    }
    let physics_age = fx.bursts.frames(&fx.backfire_style, 0.0).next().unwrap().age;
    fx.advance_visual(6.0 * dt, car.to_world);
    let visual = fx.visual_bursts.as_ref().unwrap();
    let frame = visual.frames(&fx.backfire_style, 0.0).next().expect("pop must survive to presentation");
    assert_eq!(frame.age, physics_age);
    fx.advance_visual(0.002, car.to_world);
    let visual = fx.visual_bursts.as_ref().unwrap();
    assert!(visual.frames(&fx.backfire_style, 0.0).next().unwrap().age > frame.age);
    fx.advance_visual(0.2, car.to_world);
    let mut volumes = Vec::new();
    fx.geometry(&[Mat4::IDENTITY], &mut volumes);
    assert!(volumes.is_empty(), "a finished flash must not be reimported");
}

#[test]
fn nitrous_sheds_gas_only_at_the_edges_of_a_burn() {
    let mut fx = effect();
    let mut frame = |burning, dt| {
        let mut car = state(burning);
        car.velocity = Vec3::ZERO;
        fx.step(dt, &car, None);
        fx.advance_visual(dt, car.to_world);
        let mut jets = Vec::new();
        fx.geometry(&[Mat4::IDENTITY], &mut jets);
        jets
    };
    assert!(frame(false, 0.1).is_empty());
    assert_eq!(frame(true, 0.01).len(), 1);
    let onset = frame(true, 0.08);
    assert_eq!(onset.len(), 2);
    assert!(onset[0].appearance.billow.is_none());
    let gas = &onset[1];
    let later = frame(true, 0.08);
    assert!(later[1].appearance.billow.unwrap().phase > gas.appearance.billow.unwrap().phase);
    assert!(later[1].to_world.x_axis.length() > gas.to_world.x_axis.length());
    assert!(later[1].to_world.w_axis.z > gas.to_world.w_axis.z);
    let held = frame(true, 0.4);
    assert_eq!(held.len(), 1);
    // Default 130% resolves to 83 authoring units. Once the ignition
    // surge has passed, only the bounded +/-5.5% runner pulse remains.
    let nominal = 0.78 * 0.83;
    assert!((held[0].to_world.y_axis.length() / nominal - 1.0).abs() < 0.056);
    assert_eq!(held[0].appearance.tail_color[3], 0.0);
    frame(false, 0.01);
    let released = frame(false, 0.19);
    assert_eq!(released.len(), 1);
    assert!(released[0].appearance.billow.is_some());
    assert!(frame(false, 0.11).is_empty());
}

#[test]
fn disabling_fire_or_motion_does_not_leave_a_detached_cloud() {
    let mut fx = effect();
    fx.step(0.01, &state(true), None);
    fx.step(0.10, &state(true), None);
    let mut volumes = Vec::new();
    fx.appearance.turbulence = 0;
    fx.geometry(&[Mat4::IDENTITY], &mut volumes);
    assert_eq!(volumes.len(), 1);
    volumes.clear();
    fx.appearance.turbulence = 100;
    fx.appearance.brightness = 0;
    fx.geometry(&[Mat4::IDENTITY], &mut volumes);
    assert!(volumes.is_empty());
    fx.appearance.brightness = 100;
    fx.disconnect();
    fx.geometry(&[Mat4::IDENTITY], &mut volumes);
    assert!(volumes.is_empty());
}

#[test]
fn staggered_outlets_stay_attached_and_repeat_for_the_same_frame() {
    let mut fx = effect();
    let mut car = state(true);
    car.velocity = Vec3::ZERO;
    fx.step(0.01, &car, None);
    fx.step(0.4, &car, None);
    let pipes = [Mat4::IDENTITY, Mat4::from_translation(Vec3::Y * 0.12)];
    let mut jets = Vec::new();
    fx.geometry(&pipes, &mut jets);
    fx.geometry(&pipes, &mut jets);
    assert_eq!(jets.len(), 4);
    assert_ne!(jets[0].intensity, jets[1].intensity);
    for (index, pipe) in pipes.into_iter().enumerate() {
        let root = jets[index].to_world.transform_point3(-0.5 * Vec3::Y);
        assert!(root.abs_diff_eq((car.to_world * pipe).transform_point3(Vec3::ZERO), 1e-5));
        assert_eq!(jets[index].intensity, jets[index + 2].intensity);
        assert_eq!(jets[index].to_world, jets[index + 2].to_world);
    }
}

#[test]
fn only_loaded_events_can_throw_embers_and_the_particles_cool_in_flight() {
    let world = blackbox_collision::CollisionWorld::default();
    let frame = |fx: &Enhanced| {
        let mut layer = blackbox_gfx::EffectLayer::default();
        fx.embers(&[Mat4::IDENTITY], &world, Vec3::new(17.0, 29.0, 1.0), Vec3::X, &mut layer);
        assert_eq!(layer.streaks.len(), layer.glows.len());
        assert!(layer.drifting_streaks.is_empty(), "a shift burst keeps its own exposure");
        layer.streaks
    };
    let mut fx = effect();
    let mut car = state(false);
    car.exhaust_load = 0.3;
    fx.step(0.01, &car, Some(crate::garage::BackfireEvent::Shift));
    assert!(frame(&fx).is_empty());
    let mut loaded = effect();
    car.exhaust_load = 1.0;
    loaded.step(0.01, &car, Some(crate::garage::BackfireEvent::Shift));
    loaded.step(0.02, &car, None);
    let early = frame(&loaded);
    assert!(!early.is_empty());
    loaded.step(0.044, &car, None);
    let later = frame(&loaded);
    assert!((8..=12).contains(&(later.len() / 6)));
    assert!(later.len() > early.len());
    assert!(later[0].color[1] < early[0].color[1]);
    assert_ne!(later[0].position, early[0].position);
    car.nitrous = true;
    loaded.step(0.016, &car, None);
    assert!(!frame(&loaded).is_empty(), "re-ignition cannot erase a spray in flight");
    loaded.enabled = false;
    assert!(frame(&loaded).is_empty());
    loaded.enabled = true;
    loaded.step(0.2, &car, None);
    assert!(frame(&loaded).is_empty());
}

#[test]
fn a_fireball_lights_follows_the_look_and_burns_out_after_release() {
    let pipes = [Mat4::from_rotation_y(-std::f32::consts::FRAC_PI_2)];
    let mut effect = effect();
    effect.appearance = crate::garage::ExhaustSelection::street();
    let mut out = Vec::new();
    let frames = |effect: &mut Enhanced, burning: bool, count: usize| {
        for _ in 0..count {
            effect.step(1.0 / 60.0, &state(burning), None);
            effect.advance_visual(1.0 / 60.0, state(burning).to_world);
        }
        let mut out = Vec::new();
        assert!(effect.geometry(&pipes, &mut out));
        out
    };
    assert!(frames(&mut effect, false, 3).is_empty());
    let first = frames(&mut effect, true, 1);
    let ball = first.iter().find_map(|v| v.appearance.fireball).unwrap();
    assert!(ball.front < 0.5, "it grows out of the pipe");
    assert!(first.iter().any(|v| v.appearance.billow.is_some()) && !effect.sparks.is_empty(), "smoke and sparks fly");
    effect.advance_visual(0.06, state(true).to_world);
    let mut layer = blackbox_gfx::EffectLayer::default();
    let world = blackbox_collision::CollisionWorld::default();
    effect.embers(&pipes, &world, Vec3::new(17.0, 29.0, 1.0), Vec3::X, &mut layer);
    assert!(!layer.streaks.is_empty());
    assert!(layer.drifting_streaks.iter().cloned().flatten().eq(0..layer.streaks.len()));
    let steady = frames(&mut effect, true, 60);
    let is_fire = |v: &&FlameVolume| v.appearance.fireball.is_some();
    assert_eq!(steady.iter().filter(is_fire).count(), 1, "one flame a pipe");
    let steady: Vec<_> = steady.iter().filter(is_fire).cloned().collect();
    let ball = steady[0].appearance.fireball.unwrap();
    assert!(ball.nozzle.abs_diff_eq(state(true).to_world.transform_point3(Vec3::ZERO), 1e-4));
    assert!(ball.front > 1.2 && ball.back < 0.0 && ball.length() > 0.5);
    assert_eq!(steady[0].appearance.root_color[2], 1.0);
    let dying = frames(&mut effect, false, 5);
    let last = dying.iter().find_map(|v| v.appearance.fireball).unwrap();
    assert!(last.back > 0.0, "the last gas leaves the pipe");
    assert!(frames(&mut effect, false, 30).is_empty());
    (effect.appearance.street.sparks, effect.appearance.street.smoke) = (0, 0);
    effect.sparks.clear();
    assert!(frames(&mut effect, true, 40).iter().all(|v| v.appearance.fireball.is_some()));
    assert!(effect.sparks.is_empty(), "both can be switched off");
    effect.disconnect();
    effect.geometry(&pipes, &mut out);
    assert!(out.is_empty());
    effect.set_preview(true);
    effect.geometry(&pipes, &mut out);
    assert!(out[0].appearance.fireball.is_some(), "the F6 page shows it on a parked car");
    let end = |out: &[FlameVolume]| {
        let ball = out[0].appearance.fireball.unwrap();
        (ball.along(0.05).z - ball.control.z * 0.095, ball.along(1.0).z)
    };
    let usual = end(&out);
    out.clear();
    effect.appearance.street.rise = 0;
    effect.appearance.width = 0;
    effect.geometry(&pipes, &mut out);
    let level = end(&out);
    assert!((usual.0 - level.0).abs() < 1e-3 && usual.1 > level.1 + 0.2, "it rises at its end, not at the pipe");
}
