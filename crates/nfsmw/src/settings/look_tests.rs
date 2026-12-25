use nfsmw_config::settings::look::MARK;

use super::*;
use crate::settings::levels::{Group, Level};
use crate::settings::{GraphicsQuality, VisualStyle, write};

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("nfsmw-look-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The settings a file at `path` gives, as the game loads them.
fn read(path: &Path) -> Settings {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    resolve(file::parse(&text, "test"), under(Some(path)))
}

#[test]
fn a_new_profile_has_the_standard_look_and_keeps_it_when_something_is_saved() {
    let folder = folder("new");
    let path = folder.join("config.toml");
    let fresh = read(&path);
    assert_eq!(fresh, standard());
    assert_eq!((fresh.motion_blur, fresh.motion_blur_strength), (true, 0.2));
    assert_eq!(fresh.appearance.treatment_strength, Some(0.34));
    std::fs::write(&path, "game_dir = 'C:/game'\nmods = 'all'\n").unwrap();
    assert_eq!(read(&path), standard(), "the setup writes the folder of the game first");
    write::write(&path, &Partial { vsync: Some(!fresh.vsync), ..Partial::default() }).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains(MARK));
    assert_eq!(read(&path), Settings { vsync: !fresh.vsync, ..fresh });
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn a_profile_from_before_the_look_keeps_what_it_showed() {
    let folder = folder("old");
    let path = folder.join("config.toml");
    std::fs::write(&path, "master_volume = 40\n").unwrap();
    let before = Settings::from(file::parse("master_volume = 40", "test"));
    assert_eq!(read(&path), before);
    write::write(&path, &Partial { vsync: Some(!before.vsync), ..Partial::default() }).unwrap();
    assert!(!std::fs::read_to_string(&path).unwrap().contains(MARK));
    assert_eq!(read(&path), Settings { vsync: !before.vsync, ..before });
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn the_standard_look_is_the_ultra_preset_of_the_enhanced_style() {
    let look = standard();
    assert_eq!(look.visual_style(), VisualStyle::Enhanced);
    assert_eq!(look.overall_quality(), Some(GraphicsQuality::VeryHigh));
    for group in Group::ALL {
        assert_eq!(look.level(group), Level::At(GraphicsQuality::VeryHigh), "{group:?}");
    }
    assert_eq!(look.night_brightness(), Some(1.0));
}

#[test]
fn the_look_says_nothing_about_the_pc_it_was_made_on() {
    let table: Table = TEXT.parse().unwrap();
    for key in ["game_dir", "window_mode", "resolution", "monitor", "vsync", "max_fps", "upscaler", "backend", "reflex"]
    {
        assert!(!table.contains_key(key), "{key}");
    }
}

/// A copy of a config that is played with: `NFSMW_CONFIG_COPY=<file>`. It is only read.
#[test]
#[ignore = "needs a copy of a config file in NFSMW_CONFIG_COPY"]
fn a_real_config_is_unchanged_by_loading_and_saving_it() {
    let source = std::env::var("NFSMW_CONFIG_COPY").expect("a copy of a config file");
    let text = std::fs::read_to_string(source).unwrap();
    let folder = folder("real");
    let path = folder.join("config.toml");
    std::fs::write(&path, &text).unwrap();
    let before = Settings::from(file::parse(&text, "copy"));
    assert_eq!(read(&path), before, "loading adds nothing");
    write::write(&path, &before.graphics_layer()).unwrap();
    assert_eq!(read(&path), before, "neither does saving");
    assert_eq!(before.appearance.style, VisualStyle::Enhanced);
    for group in Group::ALL {
        println!("{group:?}: {:?}", before.level(group));
    }
    println!(
        "preset {:?}, night {:?}, rays {:?}",
        before.overall_quality(),
        before.night_brightness(),
        before.ray_mode(true)
    );
    std::fs::remove_dir_all(folder).unwrap();
}
