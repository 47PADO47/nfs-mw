use nfsmw_config::settings::look::MARK;
use nfsmw_config::settings::shared::flat;

use super::*;
use crate::devtools::{ShowMetrics, ShowReadout};
use crate::settings::levels::{Group, Level};
use crate::settings::{GraphicsPreset, GraphicsQuality, UpscaleQuality, VisualStyle, WindowMode, write};

fn folder(name: &str) -> std::path::PathBuf {
    let folder = std::env::temp_dir().join(format!("nfsmw-look-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    folder
}

/// The settings a file at `path` gives, as the game loads them.
fn read(path: &Path) -> Settings {
    saved(path)
}

#[test]
fn a_new_profile_has_the_standard_look_and_keeps_it_when_something_is_saved() {
    let folder = folder("new");
    let path = folder.join("config.toml");
    let fresh = read(&path);
    assert_eq!(fresh, standard());
    assert_eq!((fresh.motion_blur, fresh.motion_blur_strength), (true, 0.2));
    assert_eq!(fresh.appearance.treatment_strength, Some(0.4));
    assert_eq!((fresh.vsync, fresh.modern_blur.enabled), (false, true));
    assert_eq!((fresh.window_mode, fresh.traffic_lights), (WindowMode::Borderless, true));
    assert_eq!((fresh.show_metrics, fresh.show_readout), (ShowMetrics::Off, ShowReadout::Off), "no debug text");
    assert_eq!(fresh.master_volume, crate::settings::Percent(100), "the sound stays as in the original");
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
    assert_eq!((before.window_mode, before.show_readout), (WindowMode::Windowed, ShowReadout::Minimal));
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
    let table = table();
    for key in ["game_dir", "resolution", "monitor", "max_fps", "backend", "reflex", "language"] {
        assert!(!table.contains_key(key), "{key}");
    }
    let new = standard();
    assert_eq!((new.upscaler, new.upscale_quality), (UpscaleMode::Auto, UpscaleQuality::Auto), "each PC picks its own");
}

/// A profile that started with the first look keeps it, and what is called Enhanced stays Enhanced.
#[test]
fn a_profile_with_the_first_look_keeps_what_it_showed() {
    let folder = folder("first");
    let path = folder.join("config.toml");
    std::fs::write(&path, "graphics_look = 1\nmaster_volume = 40\n").unwrap();
    let before = read(&path);
    assert_eq!((before.upscaler, before.vsync), (UpscaleMode::Fsr1, true));
    assert_eq!((before.window_mode, before.show_readout), (WindowMode::Windowed, ShowReadout::Minimal));
    assert_eq!((before.appearance.treatment_strength, before.modern_blur.enabled), (Some(0.34), false));
    assert_eq!(
        (before.visual_style(), before.overall_quality()),
        (VisualStyle::Enhanced, Some(GraphicsQuality::VeryHigh))
    );
    write::write(&path, &Partial { max_fps: Some("60".parse().unwrap()), ..Partial::default() }).unwrap();
    assert!(std::fs::read_to_string(&path).unwrap().contains("graphics_look = 1"));
    assert_eq!(read(&path), Settings { max_fps: "60".parse().unwrap(), ..before });
    std::fs::remove_dir_all(folder).unwrap();
}

#[test]
fn an_older_preset_leaves_auto_on_in_a_new_profile_only() {
    let folder = folder("preset");
    let path = folder.join("config.toml");
    for (look, upscaler) in [(1, UpscaleMode::Fsr1), (2, UpscaleMode::Auto)] {
        std::fs::write(&path, format!("graphics_look = {look}\ngraphics_preset = 'high'\n")).unwrap();
        let settings = read(&path);
        assert_eq!((settings.upscaler, settings.graphics_preset), (upscaler, GraphicsPreset::High));
    }
    let mut new = standard();
    new.apply_preset(GraphicsPreset::Medium);
    assert_eq!((new.upscaler, new.settle_preset()), (UpscaleMode::Auto, false));
    new.apply_preset(GraphicsPreset::Low);
    assert_eq!(new.upscaler, UpscaleMode::Bilinear);
    std::fs::remove_dir_all(folder).unwrap();
}

/// Every setting of a file that is not what a new profile gets: `NFSMW_CONFIG_COPY=<file>`, with the older look beside it.
#[test]
#[ignore = "needs a copy of a config file in NFSMW_CONFIG_COPY"]
fn a_real_config_beside_a_new_profile() {
    let source = std::env::var("NFSMW_CONFIG_COPY").expect("a copy of a config file");
    let listed = |settings: &Settings| {
        let text = String::from_utf8(crate::saves::settings_payload(settings).unwrap()).unwrap();
        let mut all = flat(&text.parse().unwrap());
        // A save leaves out some of the graphics.
        all.extend(crate::settings::launcher_tests::listed(settings));
        all
    };
    let [own, first, new] = [read(Path::new(&source)), first_standard(), standard()].map(|settings| listed(&settings));
    let shown = |table: &Table, key: &str| table.get(key).map_or_else(|| "-".to_owned(), ToString::to_string);
    let keys: std::collections::BTreeSet<_> = own.keys().chain(first.keys()).chain(new.keys()).collect();
    for key in keys {
        let [own, first, new] = [&own, &first, &new].map(|table| shown(table, key));
        if own != first || own != new {
            println!("DIFF|{key}|{first}|{own}|{new}");
        }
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
    let look = of_file(&text.parse().unwrap());
    assert_ne!(look, layer(), "it is from before");
    let before = resolve(file::parse(&text, "copy"), look);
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
