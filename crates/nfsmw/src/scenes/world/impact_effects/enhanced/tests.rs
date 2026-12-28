use super::*;
use blackbox_gfx::EffectLayer;

fn wall(material: &str, speed: f32, closing: f32, impulse: f32) -> RawContact {
    let v = Vec3::new(-closing, 0.0, speed);
    RawContact::new(Kind::World, vlt_hash(material), Vec3::new(0.0, 0.5, 6.0), Vec3::X, v, impulse, v)
}
fn slide(rate: u32, load: f32, speed: f32, surface: &str, repeats: usize) -> WallFx {
    let mut fx = WallFx::default();
    let dt = 1.0 / rate as f32;
    for _ in 0..rate {
        fx.begin(dt);
        for _ in 0..repeats {
            fx.offer(1, wall(surface, speed, 0.5, load * dt), Vec3::ZERO);
        }
        fx.finish(dt);
    }
    fx
}
#[test]
fn friction_depends_on_motion_and_load_not_probe_count() {
    let count = |load, speed, n| slide(120, load, speed, "metal", n).emitted;
    assert_eq!(count(15.0, 2.0, 1), 0);
    assert_eq!(count(0.0, 45.0, 1), 0);
    let heavy = count(12.0, 28.0, 1);
    assert!(heavy > 2 * count(0.5, 28.0, 1));
    assert!(heavy > count(12.0, 11.0, 1));
    assert_eq!(heavy, count(12.0, 28.0, 6));
    let slow = slide(60, 12.0, 28.0, "metal", 1);
    assert!(heavy.abs_diff(slow.emitted) < 5);
}
#[test]
fn separates_hot_metal_mineral_dust_and_wood_chips() {
    let particles = |s| slide(120, 16.0, 35.0, s, 1).particles;
    assert!(particles("metal").iter().all(|p| p.kind == KindFx::Hot));
    assert!(particles("concrete").iter().any(|p| p.kind == KindFx::Dust));
    let wood = particles("wood");
    assert!(wood.iter().any(|p| p.kind == KindFx::Chip));
    assert!(!wood.iter().any(|p| p.kind == KindFx::Hot));
}
#[test]
fn impact_is_a_single_burst_and_leaving_stops_births() {
    let mut fx = WallFx::default();
    let dt = 1.0 / 120.0;
    for _ in 0..5 {
        fx.begin(dt);
        fx.offer(1, wall("metal", 0.0, 13.0, 7.0), Vec3::ZERO);
        fx.finish(dt);
    }
    assert_eq!(fx.particles.iter().filter(|p| p.kind == KindFx::Flash).count(), 1);
    let count = fx.emitted;
    assert!((120..=132).contains(&count));
    for _ in 0..90 {
        fx.begin(dt);
        fx.finish(dt);
    }
    assert_eq!(fx.emitted, count);
    assert!(fx.particles.is_empty() && fx.contacts.is_empty());
}
#[test]
fn distant_walls_and_ordinary_ground_contacts_cost_no_particles() {
    let mut raw = wall("metal", 32.0, 7.0, 5.0);
    assert!(handles(raw));
    let mut fx = WallFx::default();
    fx.offer(1, raw, Vec3::X * 300.0);
    assert!(fx.contacts.is_empty());
    raw.bottom = true;
    assert!(!handles(raw));
    raw.bottom = false;
    raw.kind = Kind::Object;
    assert!(handles(raw));
    raw.kind = Kind::Ground;
    assert!(!handles(raw));
}

#[test]
fn body_slamming_hard_pavement_makes_a_low_fan_but_tire_motion_alone_does_not() {
    let velocity = Vec3::new(0.0, -5.0, 33.0);
    let mut raw = RawContact::new(Kind::Ground, vlt_hash("asphalt"), Vec3::ZERO, Vec3::Y, velocity, 2.0, velocity);
    raw.bottom = true;
    assert!(handles(raw));
    let mut fx = WallFx::default();
    fx.offer(1, raw, Vec3::ZERO);
    fx.finish(1.0 / 60.0);
    let grains: Vec<_> = fx.particles.iter().filter(|p| p.kind == KindFx::Hot).collect();
    assert!(grains.len() > 40);
    assert!(grains.iter().all(|p| p.vel.z > 0.0));
    assert!(grains.iter().filter(|p| p.radius < 0.0075).count() > grains.len() / 2);
    raw.surface = vlt_hash("grass");
    assert!(!handles(raw));
    raw.surface = vlt_hash("asphalt");
    raw.closing = Vec3::ZERO;
    assert!(!handles(raw));
}
#[test]
fn dense_impacts_stay_bounded_and_draw_finite_geometry() {
    let mut fx = WallFx::default();
    for owner in 1..=64 {
        fx.offer(owner, wall("metal", 45.0, 16.0, 7.0), Vec3::ZERO);
    }
    fx.finish(0.01);
    assert_eq!(fx.particles.len(), LIMIT);
    let mut layer = EffectLayer::default();
    fx.draw(Vec3::ZERO, Vec3::X, Vec3::X * 28.0, &mut layer);
    assert!(!layer.streaks.is_empty() && !layer.glows.is_empty());
    assert!(layer.streaks.iter().chain(&layer.glows).all(|p| Vec3::from(p.position).is_finite()));
}

#[test]
#[ignore = "installed data"]
fn installed_material_families_guide_impact_response() {
    let (_, db) = super::super::tests::installed();
    let mut fx = WallFx::default();
    for (name, expected) in [
        ("bumper", Surface::Plastic),
        ("carbody", Surface::Metal),
        ("wetpaved", Surface::Masonry),
        ("glass", Surface::Glass),
        ("grass", Surface::Soft),
    ] {
        assert_eq!(fx.material(&db, vlt_hash(name)), expected, "{name}");
    }
}

fn object(material: &str) -> RawContact {
    RawContact { kind: Kind::Object, ..wall(material, 12.0, 12.0, 6.0) }
}
#[test]
fn paired_contacts_share_one_spray_and_leave_no_old_sprites() {
    use super::super::{Contact, ImpactEffects};
    let life = std::rc::Rc::new(());
    let contact = |owner, class: &str, raw| Contact {
        source: blackbox_attrib::RefSpec { class: vlt_hash(class), collection: 1 },
        owner,
        raw,
        lifetime: std::rc::Rc::downgrade(&life),
    };
    let run = |hits: Vec<Contact>| {
        let mut fx = ImpactEffects { enhanced: true, ..Default::default() };
        // Synthetic contacts have no source table. Exercise coalescing after selection.
        for c in hits {
            fx.wall.route(&Default::default(), c.owner, c.raw, Vec3::ZERO, c.source.class == vlt_hash("smackable"));
        }
        fx.wall.finish(0.01);
        assert!(fx.banks.is_empty());
        fx.wall
    };
    let first = contact(2, "pvehicle", object("metal"));
    let other = RawContact { normal: -first.raw.normal, ..first.raw };
    let single = run(vec![first.clone()]);
    assert!(single.emitted > 12);
    let cars = run(vec![first.clone(), contact(3, "pvehicle", other)]);
    assert_eq!(cars.emitted, single.emitted);
    let debris = contact(4, "smackable", RawContact { own_surface: vlt_hash("glass"), detached: true, ..other });
    for hits in [vec![first.clone(), debris.clone()], vec![debris, first]] {
        let fx = run(hits);
        assert!(!fx.particles.is_empty());
        assert!(fx.particles.iter().all(|p| p.kind == KindFx::Glass));
        assert!(fx.spill(Vec3::ZERO).is_none());
    }
}

#[test]
fn loose_plastic_does_not_turn_into_metal_on_the_road() {
    let raw = RawContact { kind: Kind::Ground, normal: Vec3::Y, own_surface: vlt_hash("plastic"), ..object("asphalt") };
    let mut fx = WallFx::default();
    fx.route(&Default::default(), 1, raw, Vec3::ZERO, true);
    fx.finish(0.01);
    assert!(!fx.particles.is_empty());
    assert!(fx.particles.iter().all(|p| p.kind == KindFx::Plastic));
    assert!(fx.spill(Vec3::ZERO).is_none());
}

#[test]
fn spill_is_local_bounded_and_expires() {
    let mut fx = WallFx::default();
    fx.offer(1, object("metal"), Vec3::ZERO);
    fx.finish(0.01);
    let lights = fx.spill(Vec3::ZERO).unwrap();
    assert!(lights.iter().all(|l| l.valid() && !l.casts_shadow));
    assert!(fx.spill(Vec3::Z * 80.0).is_none());
    fx.begin(0.05);
    assert!(fx.spill(Vec3::ZERO).unwrap()[0].color[0] < lights[0].color[0]);
    fx.begin(0.06);
    assert!(fx.spill(Vec3::ZERO).is_none());
}

#[test]
fn fast_hot_rebound_sheds_a_cooler_finer_fragment() {
    let mut fx = WallFx::default();
    fx.offer(1, object("metal"), Vec3::ZERO);
    fx.finish(0.01);
    let hot = fx.particles.iter().find(|p| p.kind == KindFx::Hot && p.seed > 0.75).unwrap();
    assert!(hot.split(Vec3::Z, 0.3).is_none());
    let small = hot.split(Vec3::Z, 4.0).unwrap();
    assert!(small.bounced && small.radius < hot.radius && small.life < hot.life);
    assert!(small.split(Vec3::Z, 5.0).is_none());
}

#[test]
fn spark_tuning_scales_bursts_without_adding_scrapes_or_light() {
    let run = |impact| {
        let mut fx =
            WallFx { tuning: SparkTuning { impact, light: 0, scrape: 0, ..Default::default() }, ..Default::default() };
        fx.offer(1, wall("metal", 21.0, 12.0, 8.0), Vec3::ZERO);
        fx.finish(0.01);
        assert!(fx.spill(Vec3::ZERO).is_none());
        fx.emitted
    };
    assert_eq!(run(0), 0);
    assert!(run(50) < run(100));
}

#[test]
#[ignore = "installed source-to-surface collision tables"]
fn installed_wooden_debris_sliding_on_concrete_does_not_inherit_metal_sparks() {
    use super::super::{Contact, ImpactEffects};
    let (_, db) = super::super::tests::installed();
    let life = std::rc::Rc::new(());
    for (name, expected) in [("genericwood_frag", false), ("glassshatter1", false), ("tollbooth", true)] {
        let mut fx = ImpactEffects::enhanced_for_test();
        let mut raw = RawContact::new(
            Kind::Ground,
            vlt_hash("concrete"),
            Vec3::ZERO,
            Vec3::Y,
            Vec3::X * 24.0,
            1.0,
            Vec3::X * 24.0,
        );
        // No material hint on the fragment. Its own profile still decides.
        raw.own_surface = 0;
        let contact = Contact {
            source: blackbox_attrib::RefSpec { class: vlt_hash("smackable"), collection: vlt_hash(name) },
            owner: 1,
            lifetime: std::rc::Rc::downgrade(&life),
            raw,
        };
        for _ in 0..12 {
            fx.step(&db, [contact.clone()], Vec3::ZERO, 1.0 / 60.0);
        }
        assert!(!fx.has_sprite_sparks());
        assert_eq!(fx.wall.particles.iter().any(|p| p.kind == KindFx::Hot), expected, "{name} {}", fx.status());
    }
}
