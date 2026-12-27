use std::path::PathBuf;

use nfsmw_career::save::layout::{PROFILE_LEN, profile::OPTIONS};

use super::*;

/// A profile folder under the system temp dir, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Scratch {
        let root = std::env::temp_dir().join(format!("nfsmw-career-options-{}-{test}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        Scratch(root)
    }

    fn dir(&self) -> ProfileDir {
        ProfileDir::new(self.0.clone())
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A save whose options block holds `options`.
fn save_with(options: &[(usize, u8)]) -> Vec<u8> {
    let mut buffer = vec![0u8; PROFILE_LEN];
    options.iter().for_each(|(at, value)| buffer[OPTIONS + at] = *value);
    ProfileSave::from_profile_buffer(&buffer).unwrap().to_bytes()
}

#[test]
fn an_alias_named_after_the_options_file_keeps_its_profile() {
    let scratch = Scratch::new("collision");
    let dir = scratch.dir();
    let alias = "options.toml";
    let bytes = save_with(&[]);
    dir.write(alias, &bytes).unwrap();
    create_in(&dir, alias, None);
    assert_eq!(dir.read(alias).unwrap(), bytes);
    assert!(read(&dir.options_path(alias).unwrap()).is_some());
    dir.remove(alias).unwrap();
    assert!(!dir.root().join(alias).exists());
}

#[test]
fn a_new_career_starts_on_the_originals_settings() {
    let scratch = Scratch::new("new");
    create_in(&scratch.dir(), "PLAYER", None);
    let kept = read(&scratch.dir().options_path("PLAYER").unwrap()).unwrap();
    assert_eq!(kept.camera_mode, Some(CameraMode::Close));
    assert_eq!(kept.transmission, Some(Transmission::Automatic));
    assert_eq!(kept.rear_view_mirror, Some(true));
    assert_eq!(kept.free_roam_map_mode, Some(MinimapMode::Fixed));
    assert_eq!(kept.race_map_mode, Some(MinimapMode::Rotating));
    assert!(kept.game_moments.unwrap().camera);
}

#[test]
fn a_new_career_does_not_inherit_the_file_of_a_deleted_one() {
    let scratch = Scratch::new("stale");
    let path = scratch.dir().options_path("PLAYER").unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "camera_mode = 'far'").unwrap();
    create_in(&scratch.dir(), "PLAYER", None);
    assert_eq!(read(&path).unwrap().camera_mode, Some(CameraMode::Close));
}

#[test]
fn a_new_career_takes_the_players_units_and_only_a_first_start_the_languages() {
    let units = |set, english| layer(new_options(set, english)).speed_units.unwrap();
    for english in [true, false] {
        assert_eq!(units(Some(SpeedUnits::Metric), english), SpeedUnits::Metric);
        assert_eq!(units(Some(SpeedUnits::Imperial), english), SpeedUnits::Imperial);
    }
    assert_eq!(units(None, true), SpeedUnits::Imperial);
    assert_eq!(units(None, false), SpeedUnits::Metric);
}

#[test]
fn an_original_save_brings_its_own_options() {
    let scratch = Scratch::new("import");
    let dir = scratch.dir();
    let save = save_with(&[(0x17, 1), (0x18, 2), (0x19, 1), (0x68, 4), (0x6D, 1)]);
    import(&dir, "OLD", &save).unwrap();
    let kept = read(&dir.options_path("OLD").unwrap()).unwrap();
    assert_eq!(kept.camera_mode, Some(CameraMode::SuperFar));
    assert_eq!(kept.transmission, Some(Transmission::Manual));
    assert_eq!(kept.rear_view_mirror, Some(false));
    assert_eq!(kept.speed_units, Some(SpeedUnits::Metric));
    assert_eq!(kept.race_map_mode, Some(MinimapMode::Off));
    assert_eq!(kept.free_roam_map_mode, Some(MinimapMode::Rotating));
    assert!(!kept.game_moments.unwrap().camera);
    assert!(dir.aliases().is_empty(), "the settings alone are not a career");
}

#[test]
fn a_career_this_build_already_has_is_left_alone() {
    let scratch = Scratch::new("existing");
    let dir = scratch.dir();
    let save = save_with(&[(0x68, 4)]);
    dir.write("OLD", &save).unwrap();
    import(&dir, "OLD", &save).unwrap();
    assert!(read(&dir.options_path("OLD").unwrap()).is_none(), "an existing career keeps the general settings");
}

#[test]
fn a_missing_or_broken_file_means_the_general_settings() {
    let scratch = Scratch::new("broken");
    let path = scratch.dir().options_path("PLAYER").unwrap();
    assert!(read(&path).is_none());
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "camera_mode = ").unwrap();
    assert!(read(&path).is_none());
    std::fs::write(&path, [0xFF, 0xFE, 0x00]).unwrap();
    assert!(read(&path).is_none());
}

#[test]
fn one_bad_value_does_not_lose_the_others_and_foreign_keys_do_nothing() {
    let scratch = Scratch::new("partly");
    let path = scratch.dir().options_path("PLAYER").unwrap();
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "camera_mode = 'nowhere'\ntransmission = 'manual'\nvsync = false").unwrap();
    let kept = read(&path).unwrap();
    assert_eq!(kept, Partial { transmission: Some(Transmission::Manual), ..Partial::default() });
}
