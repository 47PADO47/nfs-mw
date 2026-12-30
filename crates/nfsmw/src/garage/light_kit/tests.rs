use super::*;
use glam::{Mat4, Vec3};

fn stand() -> Mount {
    Mount {
        center: Vec3::Z * 0.2,
        half: Vec3::new(2.2, 1.0, 0.7),
        sill: -0.9..0.9,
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
    assert!(kit.lines(&parts, &body, 0.0, 1.0).is_empty());
    parts.slots.insert(TYPE.into(), "solid".into());
    let night = kit.lines(&parts, &body, 0.0, 1.0);
    assert_eq!(night.len(), 4);
    assert!(night.iter().all(|l| l.valid()));
    assert!(night[2].center[2] < night[3].center[2]);
    assert!(kit.lines(&parts, &body, 0.0, 0.0)[0].color[2] < night[0].color[2] * 0.1);
    body.rear = false;
    assert_eq!(kit.lines(&parts, &body, 0.0, 1.0).len(), 3);
    parts.slots.insert(LAYOUT.into(), "sides".into());
    assert_eq!(kit.lines(&parts, &body, 0.0, 1.0).len(), 2);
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
        let a = kit.lines(&parts, &body, 0.0, 1.0);
        let b = kit.lines(&parts, &body, next, 1.0);
        assert!(a.iter().chain(&b).all(|s| s.valid()));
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
        let [front, _, rear, _] = model.wheel_setup.as_ref().unwrap().tire_offsets;
        assert!(body.center.x + body.sill.start >= rear[0] + rear[3] - 1e-5);
        assert!(body.center.x + body.sill.end <= front[0] - front[3] + 1e-5);
        let height = body.center.z + model.floor_height;
        println!("{name} nominal tube height {height:.3} m, half width {:.3} m", body.half.y);
        assert!((0.149..=0.341).contains(&height));
        height
    });
    assert!(high > low + 0.05);
    // A non-customizable vehicle without a body slot must not get strips.
    let suv = load_customized_driving(&dir, "COPSUV", &options, &Selection::default()).unwrap();
    assert!(Mount::body(&suv, Mat4::IDENTITY).is_none());
}
