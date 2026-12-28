use super::*;

#[test]
fn custom_grid_slots_retain_the_primary_intro_engine_cue() {
    let mut bytes = Vec::new();
    for slot in 0..16 {
        bytes.extend_from_slice(&(2 * u32::from(slot == 0)).to_le_bytes());
        if slot == 0 {
            for time in [0.0_f32, 1.0] {
                bytes.extend_from_slice(&time.to_le_bytes());
                bytes.extend_from_slice(&4200_i32.to_le_bytes());
                bytes.extend_from_slice(&70_i32.to_le_bytes());
            }
        }
    }
    for links in [vec![(3, Target::Player)], Vec::new()] {
        let mut nis = NisPlayer::default();
        nis.start(plan("IntroNis04", NisKind::Intro)).unwrap();
        nis.play.as_mut().unwrap().revs = Some(nfsmw_data::sound::NisRevs::parse(&bytes).unwrap());
        nis.set_links(links);
        assert_eq!(nis.player_rev(), None, "other scenes must not borrow the primary cue");
        nis.keep_player_in_place();
        assert_eq!(nis.player_rev().unwrap().rpm, 4200.0);
    }
}

#[test]
fn the_grid_lights_racers_until_an_explicit_switch_without_forcing_police_lamps() {
    let mut nis = NisPlayer::default();
    nis.start(plan("GenericStart", NisKind::Intro)).unwrap();
    let rival = Target::Traffic(1);
    let police = Target::Spawned(2);
    nis.set_links(vec![(0, Target::Player), (1, rival), (8, police)]);
    assert_eq!(nis.car_motion(Target::Player).unwrap().0.lights, None);
    nis.keep_player_in_place();
    for target in [Target::Player, rival] {
        assert_eq!(nis.car_motion(target).unwrap().0.lights, Some((false, true)));
    }
    assert_eq!(nis.car_motion(police).unwrap().0.lights, None);
    nis.play.as_mut().unwrap().motion[1].lights = Some((false, false));
    assert_eq!(nis.car_motion(rival).unwrap().0.lights, Some((false, false)));
}

#[test]
fn the_encounter_after_rog_keeps_the_players_lamps_and_releases_the_rivals() {
    let mut nis = NisPlayer::default();
    nis.start(plan("EndingNis03", NisKind::Ending)).unwrap();
    let rival = Target::Traffic(1);
    let van = Target::Spawned(2);
    nis.set_links(vec![(0, Target::Player), (1, rival), (8, van)]);
    assert_eq!(nis.car_motion(Target::Player).unwrap().0.lights, Some((false, true)));
    assert_eq!(nis.car_motion(rival).unwrap().0.lights, Some((false, false)));
    assert_eq!(nis.car_motion(van).unwrap().0.lights, None);
    nis.play.as_mut().unwrap().motion[1].lights = Some((false, true));
    assert_eq!(nis.car_motion(rival).unwrap().0.lights, Some((false, true)));
}

/// `IntroNisDD` ends on keys 59 m behind the car. The channel points the car's nose about 7 degrees below the road it
/// drives on, so following the channel lifts the eye several metres, over the wall beside the road.
#[test]
fn a_car_space_camera_follows_the_placed_players_car() {
    let mut nis = NisPlayer::default();
    let mut following = plan("IntroNisDD", NisKind::Intro);
    let behind = [-50.0, 0.0, 2.0];
    let chase = Key { space_eye: Space::Car, space_look: Space::Car, ..key([behind; 2], 0) };
    following.camera = Some(Track { keys: vec![Key { look: [[17.0, 0.0, 0.5]; 2], ..chase }], ..track(3.0, 0) });
    nis.start(following).unwrap();
    assert_eq!(nis.camera_target(), None);
    nis.set_links(vec![(0, Target::Traffic(1)), (1, Target::Player)]);
    assert_eq!(nis.camera_target(), Some(Target::Player), "the player's car, whichever channel it has");
    let at = Vec3::new(100.0, 20.0, 110.0);
    for degrees in [0.0_f32, -7.0] {
        let rotation = glam::Quat::from_rotation_y(-degrees.to_radians());
        nis.set_camera_car(CarSpot { position: at, rotation });
        let eye = nis.lens(16.0 / 9.0).unwrap().position;
        assert!((eye - (at + rotation * Vec3::from_array(behind))).length() < 1e-2, "{eye:?}");
        assert_eq!(degrees < 0.0, eye.z > at.z + 7.0, "a nose-down car lifts the eye behind it");
    }
    nis.set_links(vec![(0, Target::Traffic(1))]);
    assert_eq!(nis.camera_target(), Some(Target::Traffic(1)), "a scene without the player");
}

/// `IntroNisDD`'s chase key at 14.75 s: the car slides under a camera that keeps its direction.
#[test]
fn a_key_that_keeps_the_orientation_holds_the_shots_first() {
    let mut nis = NisPlayer::default();
    let mut scene = plan("IntroNisDD", NisKind::Intro);
    let behind = [-11.0, 0.0, 2.0];
    let chase = Key { space_eye: Space::Car, space_look: Space::Car, ..key([behind; 2], 0) };
    scene.camera = Some(Track { keys: vec![Key { keeps_orientation: true, ..chase }], ..track(3.0, 0) });
    nis.start(scene).unwrap();
    for (x, turn) in [(100.0, 0.0), (130.0, 0.6)] {
        let at = Vec3::new(x, 20.0, 110.0);
        nis.set_camera_car(CarSpot { position: at, rotation: glam::Quat::from_rotation_z(turn) });
        let eye = nis.lens(16.0 / 9.0).unwrap().position;
        assert!((eye - (at + Vec3::from_array(behind))).length() < 1e-2, "{eye:?} at a turn of {turn}");
    }
}

#[test]
fn hybrid_points_follow_the_cars_position_alone() {
    use crate::scenes::world::scene_space::place_on_car;
    let car = Some((Vec3::new(10.0, 20.0, 5.0), glam::Quat::from_rotation_z(1.0)));
    let place = |car| place_on_car(&Anchor::IDENTITY, Space::Hybrid, [1.0, 2.0, 3.0], car);
    assert_eq!(place(car), Some(Vec3::new(11.0, 22.0, 8.0)));
    assert_eq!(place(None), None);
}

#[test]
fn the_opening_take_waits_for_the_ready_counter_but_other_intros_keep_their_start() {
    for name in ["IntroNisDD", "IntroNis05"] {
        let mut nis = NisPlayer::default();
        nis.start_settling(plan(name, NisKind::Intro)).unwrap();
        nis.advance(SETTLE_SECS / 2.0);
        assert_eq!(nis.audio_request().is_none(), name == "IntroNisDD");
        nis.advance(SETTLE_SECS / 2.0);
        let request = nis.audio_request().unwrap().clone();
        assert_eq!(request.scene.as_deref(), Some(name));
        nis.advance(0.25);
        assert_eq!(nis.audio_request(), Some(&request));
        nis.stop();
        assert!(nis.audio_request().is_none());
    }
}
