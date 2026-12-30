use super::*;
use glam::{Mat4, Vec3};

fn stand() -> Mount {
    Mount {
        center: Vec3::Z * 0.2,
        half: Vec3::new(2.2, 1.0, 0.7),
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
