use super::*;
use glam::{Mat4, Vec3};

fn stand() -> Mount {
    Mount {
        center: Vec3::Z * 0.2,
        half: [2.2, 1.0],
        clearance: 0.12,
        wheels: [[1.3, 0.9], [-1.3, 0.9]],
        wheel_radius: 0.33,
        transform: Mat4::from_rotation_y(0.22),
        front: true,
        rear: true,
    }
}

#[test]
fn light_kit_follows_body_pitch_and_damage() {
    test_catalog(true);
    let kit = active().unwrap();
    let mut parts = Selection::default();
    let mut body = stand();
    let options = kit.slots(&parts);
    assert_eq!(options[0].empty_choice(), Some(0));
    assert!(kit.light(&parts, &body, 0.0, 1.0).is_none());
    parts.slots.insert(TYPE.into(), "solid".into());
    let night = kit.light(&parts, &body, 0.0, 1.0).unwrap();
    assert!(night.valid());
    assert!(night.gains.iter().all(|g| *g > 0.0));
    assert!(night.axis[2] < -0.2, "the outline pitches with the car");
    assert!(kit.light(&parts, &body, 0.0, 0.0).unwrap().color[2] < night.color[2] * 0.1);
    body.rear = false;
    let damaged = kit.light(&parts, &body, 0.0, 1.0).unwrap().gains;
    assert!(damaged[2] == 0.0 && damaged[1] > 0.0);
    parts.slots.insert(LAYOUT.into(), "sides".into());
    assert_eq!(kit.light(&parts, &body, 0.0, 1.0).unwrap().gains, [1.0, 0.0, 0.0]);
}

#[test]
fn light_kit_bumpers_take_their_own_color_and_a_save_or_catalog_without_the_new_options_looks_the_same() {
    test_catalog(true);
    let kit = active().unwrap();
    let mut parts = Selection::default();
    for (key, id) in [(TYPE, "solid"), (COLOR, "blue")] {
        parts.slots.insert(key.into(), id.into());
    }
    let old = kit.light(&parts, &stand(), 0.0, 1.0).unwrap();
    assert_eq!(old.color, old.ends);
    let before = kit.shine(&parts, &stand(), 0.0, 1.0).unwrap();
    assert_eq!(before.look, Look::Tube);
    parts.slots.insert(ENDS.into(), "red".into());
    parts.slots.insert(STYLE.into(), "led".into());
    let new = kit.light(&parts, &stand(), 0.0, 1.0).unwrap();
    assert!(new.color == old.color && new.ends[0] > 1.0 && new.ends[2] < 0.1);
    assert_eq!(kit.shine(&parts, &stand(), 0.0, 1.0).unwrap().look, Look::Led);
    // The catalog of version 1.0.0 had no styles: it still loads and keeps its shorter menu.
    let text = include_str!("../../../../../mods/underglow/light-kit.toml");
    let first = Catalog::parse(text.split("styles = [").next().unwrap()).unwrap();
    assert_eq!(first.slots(&parts).len(), 5);
    assert_eq!(first.light(&parts, &stand(), 0.0, 1.0), Some(new));
}

#[test]
fn light_kit_programs_animate_and_catalog_rejects_bad_input() {
    test_catalog(true);
    let kit = active().unwrap();
    let body = stand();
    let mut parts = Selection::default();
    for program in &kit.types[2..] {
        parts.slots.insert(TYPE.into(), program.id.clone());
        let next = program.data.period.unwrap() * 0.5;
        let a = kit.light(&parts, &body, 0.0, 1.0).unwrap();
        let b = kit.light(&parts, &body, next, 1.0).unwrap();
        assert!(a.valid() && b.valid());
        assert_ne!(a, b);
    }
    let data = include_str!("../../../../../mods/underglow/light-kit.toml");
    for invalid in [data.replace("0.9", "nan"), data.replace("red", "cyan"), data.replace("gain = 1.0", "gain = -1.0")]
    {
        assert!(Catalog::parse(&invalid).is_err());
    }
}

#[test]
#[ignore = "requires installed car assemblies"]
fn light_kit_fits_low_skirts_and_taller_stock_cars() {
    use nfsmw_data::car::{
        LoadOptions,
        customization::{Catalog, Category},
        load_customized_driving,
    };
    let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    let [low, _, high, _] = ["SUPRA", "PUNTO", "CAMARO", "IMPREZAWRX"].map(|name| {
        let mut parts = Selection::default();
        if name == "SUPRA" {
            let catalog = Catalog::load(&dir, name).unwrap();
            parts.parts[Category::Body as usize] = Some(catalog.choices[Category::Body as usize][1].hash);
        }
        let model = load_customized_driving(&dir, name, &options, &parts).unwrap();
        let body = Mount::body(&model, Mat4::IDENTITY).unwrap();
        let [front, rear] = body.wheels;
        println!("{name} half {:?}, clearance {:.3}, wheels {:?}", body.half, body.clearance, body.wheels);
        assert!(front[0] < body.half[0] && -rear[0] < body.half[0] && front[0] > rear[0] + 1.5);
        assert!([front, rear].iter().all(|w| (w[1] - body.half[1]).abs() < 0.2));
        body.clearance
    });
    assert!(high > low + 0.03);
    // A non-customizable vehicle without a body slot must not get the light.
    let suv = load_customized_driving(&dir, "COPSUV", &options, &Selection::default()).unwrap();
    assert!(Mount::body(&suv, Mat4::IDENTITY).is_none());
}
