use super::*;
use crate::settings::{CameraMode, SpeedUnits, Transmission, file};

/// A file under the system temp dir, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Scratch {
        let path = std::env::temp_dir().join(format!("nfsmw-career-layer-{}-{test}.toml", std::process::id()));
        let _ = std::fs::remove_file(&path);
        Scratch(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn general() -> Settings {
    Settings::from(Partial {
        camera_mode: Some(CameraMode::Far),
        speed_units: Some(SpeedUnits::Metric),
        minimap: Some(MinimapMode::Off),
        ..Partial::default()
    })
}

fn career() -> Partial {
    Partial { camera_mode: Some(CameraMode::Close), race_map_mode: Some(MinimapMode::Rotating), ..Partial::default() }
}

#[test]
fn a_career_uses_its_own_settings_and_leaving_it_puts_the_players_back() {
    let file = Scratch::new("restore");
    let before = general();
    let mut settings = before;
    let mut layer = CareerLayer::open_with(file.0.clone(), career(), Partial::default(), &mut settings);
    assert_eq!(settings.camera_mode, CameraMode::Close);
    assert_eq!(settings.race_map_mode, Some(MinimapMode::Rotating));
    assert_eq!(settings.speed_units, SpeedUnits::Metric, "a key the file lacks is the general one");
    settings.set_global_minimap(MinimapMode::Fixed);
    settings.transmission = Transmission::Manual;
    layer.follow(&settings, true);
    layer.close(&mut settings);
    assert_eq!(settings, before);
}

#[test]
fn a_change_in_a_career_goes_to_its_file_only_when_something_changed() {
    let scratch = Scratch::new("write");
    let mut settings = general();
    let mut layer = CareerLayer::open_with(scratch.0.clone(), career(), Partial::default(), &mut settings);
    layer.follow(&settings, true);
    assert!(!scratch.0.exists(), "nothing changed");
    settings.camera_mode = CameraMode::Bumper;
    layer.follow(&settings, true);
    assert_eq!(file::read(&scratch.0).camera_mode, Some(CameraMode::Bumper));
}

#[test]
fn a_transient_write_failure_is_retried_on_leaving_the_career() {
    let scratch = Scratch::new("retry");
    let mut settings = general();
    let mut layer = CareerLayer::open_with(scratch.0.clone(), career(), Partial::default(), &mut settings);
    settings.camera_mode = CameraMode::Hood;
    std::fs::write(&scratch.0, "invalid = [").unwrap();
    layer.follow(&settings, true);
    std::fs::write(&scratch.0, "").unwrap();
    layer.follow(&settings, true);
    assert_eq!(std::fs::metadata(&scratch.0).unwrap().len(), 0, "an idle frame must not retry disk I/O");
    layer.close(&mut settings);
    assert_eq!(file::read(&scratch.0).camera_mode, Some(CameraMode::Hood));
}

#[test]
fn a_run_that_keeps_nothing_writes_nothing() {
    let scratch = Scratch::new("no-save");
    let mut settings = general();
    let mut layer = CareerLayer::open_with(scratch.0.clone(), career(), Partial::default(), &mut settings);
    settings.camera_mode = CameraMode::Bumper;
    layer.follow(&settings, false);
    assert!(!scratch.0.exists());
}

#[test]
fn what_the_command_line_sets_holds_in_a_career_and_is_not_stored() {
    let scratch = Scratch::new("pinned");
    let pinned = Partial { camera_mode: Some(CameraMode::Far), ..Partial::default() };
    let mut settings = general();
    let mut layer = CareerLayer::open_with(scratch.0.clone(), career(), pinned, &mut settings);
    assert_eq!(settings.camera_mode, CameraMode::Far);
    settings.transmission = Transmission::Manual;
    layer.follow(&settings, true);
    let kept = file::read(&scratch.0);
    assert_eq!((kept.camera_mode, kept.transmission), (None, Some(Transmission::Manual)));
}

#[test]
fn the_two_halves_of_a_change_are_the_whole() {
    let mut change = Partial { vsync: Some(false), camera_mode: Some(CameraMode::Hood), ..Partial::default() };
    change.set_global_minimap(MinimapMode::Off);
    let (own, rest) = (change.career_keys(), change.without_career_keys());
    assert_eq!(rest, Partial { vsync: Some(false), ..Partial::default() });
    assert_eq!(own.camera_mode, Some(CameraMode::Hood));
    assert_eq!((own.free_roam_map_mode, own.race_map_mode), (Some(MinimapMode::Off), Some(MinimapMode::Off)));
    assert_eq!(own.vsync, None);
}

#[test]
fn a_player_without_a_stored_unit_plays_in_the_default_one_unless_nothing_is_set() {
    let nothing = super::super::file::parse("", "");
    let other = super::super::file::parse("vsync = false", "");
    assert_eq!(units_of(None, &nothing, SpeedUnits::Metric), None, "a first start");
    assert_eq!(units_of(None, &other, SpeedUnits::Metric), Some(SpeedUnits::Metric));
    assert_eq!(units_of(None, &nothing, SpeedUnits::Imperial), Some(SpeedUnits::Imperial));
    assert_eq!(units_of(Some(SpeedUnits::Metric), &nothing, SpeedUnits::Metric), Some(SpeedUnits::Metric));
}
