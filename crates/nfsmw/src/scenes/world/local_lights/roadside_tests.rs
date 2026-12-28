use game_install::GameDir;
use nfsmw_data::world::{DEFAULT_TRACK, WorldIndex};

#[test]
#[ignore = "requires installed scenery and animated signal textures"]
fn installed_roadside_materials() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let load = |name| {
        let i = index.by_name(name).unwrap();
        let section = &index.sections[i];
        let bytes = dir.read_range(&index.stream_file, u64::from(section.file_offset), section.size as usize).unwrap();
        nfsmw_data::world::parse_section(i, &bytes).unwrap()
    };
    let textures = load("Y0");
    let geometry = load("X0");
    use super::{Fixture, city::Style, roadside::cross_on};
    assert!(!cross_on(&textures.anims, 0.0));
    assert!(cross_on(&textures.anims, 0.5));
    assert!(!cross_on(&textures.anims, 1.0));
    for (name, style, count) in [
        ("XS_CHEVRCNRA_1_00", Style::Amber, 1),
        ("XS_MEDIANPOLE_1B_00", Style::Amber, 1),
        ("XS_MEDIANPOLEGREEN_1B_CK_00", Style::Green, 1),
        ("XO_TOLLBOOTH_LIGHT_1B_00", Style::LaneCross, 1),
        ("XS_FWY_SUPPORTLIGHTS_1A_00", Style::SignLamp, 2),
    ] {
        let solid = geometry.solids.iter().find(|s| s.name == name).unwrap();
        let lights = Fixture::read(solid);
        assert_eq!(lights.len(), count, "{name}");
        for f in lights {
            assert_eq!(f.style, style);
            if style == Style::SignLamp {
                assert!(f.position.y < -2.0 && f.direction.y > 0.7 && f.direction.z > 0.5);
            }
            if style == Style::LaneCross {
                assert!(f.position.y < -0.2 && f.direction.y < 0.0);
            }
            if let Some(marker) = nfsmw_data::world::lights::markers(solid).first() {
                assert_eq!(f.glow_position, marker.position);
            }
        }
    }
}

#[test]
#[ignore = "requires installed combined sign gantries"]
fn installed_roadside_combined_projectors() {
    use super::{Fixture, city::Style};
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let index = WorldIndex::open(&dir, DEFAULT_TRACK).unwrap();
    let s = &index.sections[index.by_name("E47").unwrap()];
    let bytes = dir.read_range(&index.stream_file, u64::from(s.file_offset), s.size as usize).unwrap();
    let hash = blackbox_hash::bstring_hash("XS_FWY_SUPPORTLIGHTS_1B_00_DEINST2_E7");
    let solids = blackbox_solid::read_solids_filtered(&bytes, |h| h == hash).unwrap();
    let lights = Fixture::read(solids.first().unwrap());
    assert_eq!(lights.len(), 8);
    let mut inward = 0;
    for f in &lights {
        eprintln!("gantry {:?} {:?}", f.position, f.direction);
        assert_eq!(f.style, Style::SignLamp);
        assert!(f.direction.z > 0.5);
        if f.position.x > 2375.0 {
            assert!(f.direction.x < -0.65);
            inward += 1;
        } else {
            assert!(f.direction.x > 0.65);
        }
    }
    assert_eq!(inward, 4);
}

#[test]
fn warning_switches_with_the_marker_and_cross_surface() {
    use super::{
        city::Style,
        roadside::{self, lit},
    };
    use crate::scenes::world::environment_lights::BlinkClock;
    use glam::{Mat4, Vec3};
    let mut clock = BlinkClock::default();
    let tri = [Vec3::ZERO, Vec3::X, Vec3::Z];
    let amber = roadside::fixture(Style::Amber, &tri, None).unwrap();
    let cross = roadside::fixture(Style::LaneCross, &tri, None).unwrap();
    let shifted = Mat4::from_translation(Vec3::X);
    assert!(!lit(&amber, shifted, &clock, true));
    clock.advance(0.42);
    assert!(lit(&amber, shifted, &clock, false));
    assert!(!lit(&amber, Mat4::IDENTITY, &clock, true));
    assert!(!lit(&cross, shifted, &clock, false));
    assert!(lit(&cross, shifted, &clock, true));
    clock.advance(0.5);
    assert!(!lit(&amber, shifted, &clock, false));
    assert!(roadside::warning("XO_CRASHBARRELA_1B_00", 2665018195).is_none());
    assert!(roadside::warning("XO_TOLLBOOTH_LIGHT_1B_00", 2051585428).is_none());
}

#[test]
fn player_beam_follows_pitch_and_keeps_traffic_and_projectors_independent() {
    use super::super::car_lights::{Kind, Lamp};
    use crate::garage::vehicle_lighting::Optics;
    use glam::{Mat4, Vec3};
    let lamp = Lamp { at: Vec3::Z * 0.68, direction: Vec3::X, kind: Kind::Head, flags: 0 };
    let car = Mat4::from_rotation_y(0.15);
    let opts = blackbox_gfx::RenderExperiments::default();
    for optics in [Optics::factory("VIPER"), Optics::PROJECTOR] {
        let ai = super::headlight(car, &lamp, 1.0, Some(optics));
        let player = super::player_beam(car, &lamp, 1.0, Some(optics), &opts);
        assert!(player.valid() && ai.valid());
        assert_eq!(ai.range, optics.reach);
        assert_eq!(ai.position, player.position);
        assert!(player.range > ai.range * 1.5);
        assert!(player.direction[2] > ai.direction[2] && player.direction[2] < -0.14);
        assert!(!ai.upper_plane.unwrap().long_throw);
        let plane = player.upper_plane.unwrap();
        assert!(plane.long_throw);
        assert_eq!(plane.asymmetric_projector, optics == Optics::PROJECTOR);
        let axis = car.transform_vector3(Vec3::X);
        assert!((0.18..0.23).contains(&Vec3::from_array(plane.normal).dot(axis)));
        let lower =
            blackbox_gfx::RenderExperiments { local_player_beam_lift: -0.8, local_player_beam_reach: 1.0, ..opts };
        let dipped = super::player_beam(car, &lamp, 1.0, Some(optics), &lower);
        assert_eq!(dipped.range, ai.range);
        assert!(dipped.direction[2] < ai.direction[2]);
    }
}
