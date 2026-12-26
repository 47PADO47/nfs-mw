//! Tests for the HUD options page's rows: each steps through its values, clamps or wraps, writes the live settings and
//! records the key for the config file.

use super::super::shown;
use super::*;

fn defaults() -> (Settings, Partial) {
    (Settings::from(Partial::default()), Partial::default())
}

#[test]
fn a_number_steps_on_its_grid_and_stops_at_its_range() {
    let (mut s, mut c) = defaults();
    assert_eq!(HudSetting::Scale.data(&s), Data::Text("100%".into()));
    assert!(HudSetting::Scale.step(&mut s, &mut c, true));
    assert_eq!(s.hud_options.scale, 1.05);
    assert_eq!(c.hud_options.scale, Some(1.05), "the key is recorded for the file");
    for _ in 0..20 {
        HudSetting::Scale.step(&mut s, &mut c, true);
    }
    assert_eq!(s.hud_options.scale, SCALE_RANGE.1, "the top of the range");
    assert!(!HudSetting::Scale.step(&mut s, &mut c, true), "no change past the end");
    for _ in 0..40 {
        HudSetting::Scale.step(&mut s, &mut c, false);
    }
    assert_eq!(s.hud_options.scale, SCALE_RANGE.0, "the bottom of the range");
    for _ in 0..3 {
        HudSetting::MapOpacity.step(&mut s, &mut c, true);
    }
    assert_eq!(s.hud_options.map_opacity, 0.5, "0.35 in steps of 0.05, with no drift");
    assert_eq!(HudSetting::MapOpacity.data(&s), Data::Text("50%".into()));
}

#[test]
fn the_unit_rows_are_sliders_in_tenths() {
    let (mut s, mut c) = defaults();
    assert_eq!(HudSetting::HudVolume.control(&s), Control::Slider(80));
    assert_eq!(HudSetting::Scale.control(&s), Control::Toggle, "the scale is a stepper");
    HudSetting::HudVolume.step(&mut s, &mut c, false);
    assert_eq!((s.hud_options.hud_volume, c.hud_options.hud_volume), (0.7, Some(0.7)));
    for _ in 0..12 {
        HudSetting::CameraShake.step(&mut s, &mut c, false);
    }
    assert_eq!(s.hud_options.camera_shake, 0.0, "0 is a steady camera");
    assert_eq!(HudSetting::CameraShake.control(&s), Control::Slider(0));
}

#[test]
fn a_switch_flips_either_way_and_records_it() {
    let (mut s, mut c) = defaults();
    assert_eq!(HudSetting::HighContrast.data(&s), shown("Off"));
    assert!(HudSetting::HighContrast.step(&mut s, &mut c, true));
    assert!(s.hud_options.high_contrast);
    assert_eq!(c.hud_options.high_contrast, Some(true));
    assert_eq!(HudSetting::HighContrast.data(&s), shown("On"));
    HudSetting::WorldMarkers.step(&mut s, &mut c, false);
    assert_eq!((s.hud_options.world_markers, c.hud_options.world_markers), (true, Some(true)));
}

#[test]
fn picking_a_preset_applies_its_options_and_records_them() {
    let (mut s, mut c) = defaults();
    s.hud_options.sounds = true;
    assert_eq!(HudSetting::Preset.data(&s), shown("Basic"));
    assert!(HudSetting::Preset.step(&mut s, &mut c, true));
    let h = s.hud_options;
    assert_eq!(h.preset, HudPreset::Advanced);
    assert!(h.advanced_telemetry && h.free_roam_extras && h.world_markers);
    assert!(h.sounds, "an option the preset does not cover stays");
    assert_eq!(c.hud_options.preset, Some(HudPreset::Advanced));
    assert_eq!(c.hud_options.advanced_telemetry, Some(true));
    assert_eq!((c.hud_options.sounds, c.hud_options.map_mode), (None, None), "and is not recorded");
    assert!(Settings::from(c).hud_options.advanced_telemetry, "the file reads back as the page shows");
    HudSetting::Preset.step(&mut s, &mut c, true);
    assert_eq!((s.hud_options.preset, s.hud_options.notifications), (HudPreset::Original, NotificationLevel::Off));
}

#[test]
fn the_extra_sounds_have_a_volume_only_while_they_are_on() {
    let (mut s, mut c) = defaults();
    assert!(!HudSetting::HudVolume.enabled(&s), "no volume for sounds that are off");
    HudSetting::Sounds.step(&mut s, &mut c, true);
    assert!(HudSetting::HudVolume.enabled(&s));
    assert_eq!(c.hud_options.sounds, Some(true));
}

#[test]
fn the_choices_cycle_and_wrap() {
    let (mut s, mut c) = defaults();
    HudSetting::MapMode.step(&mut s, &mut c, true);
    assert_eq!(s.hud_options.map_mode, MapMode::Centered);
    HudSetting::MapMode.step(&mut s, &mut c, true);
    assert_eq!(s.hud_options.map_mode, MapMode::Off, "Centered wraps to Off");
    assert_eq!(HudSetting::MapMode.data(&s), shown("Off"));
    assert!(!HudSetting::MapZoom.enabled(&s), "no zoom without a map");
    assert!(HudSetting::MapZoom.enabled(&defaults().0));
    s.hud_options.map_mode = MapMode::Expanded;
    assert_eq!(HudSetting::MapMode.data(&s), shown("Top centre"), "the expanded view reads as Top centre");
    HudSetting::MapMode.step(&mut s, &mut c, false);
    assert_eq!(s.hud_options.map_mode, MapMode::Compact, "and steps on from there");
    HudSetting::Notifications.step(&mut s, &mut c, true);
    assert_ne!(s.hud_options.notifications, NotificationLevel::Off);
    HudSetting::Palette.step(&mut s, &mut c, true);
    assert_eq!(
        (s.hud_options.palette, c.hud_options.palette),
        (HudPalette::Deuteranopia, Some(HudPalette::Deuteranopia))
    );
}

#[test]
fn the_map_orientation_is_the_minimap_setting() {
    let (mut s, mut c) = defaults();
    s.minimap = MinimapMode::Fixed;
    assert_eq!(HudSetting::MapOrientation.data(&s), shown("North up"));
    HudSetting::MapOrientation.step(&mut s, &mut c, true);
    assert_eq!((s.minimap, c.minimap), (MinimapMode::Rotating, Some(MinimapMode::Rotating)));
    assert_eq!(HudSetting::MapOrientation.data(&s), shown("Heading up"));
    assert_eq!(c.hud_options, HudLayer::default(), "not a key of the table");
    assert_eq!(s.free_roam_map_mode, Some(s.minimap));
    assert_eq!(s.race_map_mode, Some(s.minimap));
    assert_eq!(c.free_roam_map_mode, Some(s.minimap));
    assert_eq!(c.race_map_mode, Some(s.minimap));
}

#[test]
fn every_row_has_a_title_and_a_value() {
    let s = defaults().0;
    for setting in HudSetting::ALL {
        let Title::Key(key) = setting.title() else { panic!("{setting:?} has a catalogue title") };
        assert!(!crate::i18n::text(key, &Args::new()).is_empty(), "{setting:?}");
        assert_ne!(setting.data(&s), Data::Text(String::new()), "{setting:?} reads a value");
    }
}

#[test]
fn the_preview_reads_the_result_in_words() {
    let (mut s, mut c) = defaults();
    s.ui_style = UiStyle::Custom;
    assert_eq!(note(&s, String::new()), "Minimap, information like the original");
    HudSetting::HighContrast.step(&mut s, &mut c, true);
    assert_eq!(note(&s, String::new()), "Minimap, information like the original, high contrast");
    HudSetting::Preset.step(&mut s, &mut c, false);
    assert!(note(&s, String::new()).starts_with("Minimap, advanced information"));
    HudSetting::FreeRoamExtras.step(&mut s, &mut c, true);
    assert!(note(&s, String::new()).contains("custom information"), "a preset option changed by hand");
    s.ui_style = UiStyle::Original;
    assert!(!note(&s, String::new()).contains("map,"), "under another style the line says what applies");
}

#[test]
fn remastered_keeps_every_key_with_the_speed_units_after_the_orientation() {
    let rows = super::super::sections::page_for(
        crate::frontend::logic::Category::Hud,
        &crate::settings::test_caps::native(),
        Vec::new(),
        UiStyle::Remastered,
    );
    assert_eq!(rows.len(), HudSetting::ALL.len() + 1, "every key, the orientation and the speed units");
    let at = |setting| rows.iter().position(|row| row.setting == setting).expect("listed");
    assert_eq!(at(super::super::Setting::CustomHud(HudSetting::Preset)), 0, "the preset comes first");
    let orientation = at(super::super::Setting::CustomHud(HudSetting::MapOrientation));
    assert_eq!(at(super::super::Setting::SpeedUnits), orientation + 1);
    assert_eq!(rows.last().map(|row| row.setting), Some(super::super::Setting::CustomHud(HudSetting::Haptics)));
}

#[test]
fn hud_settings_have_one_home_and_custom_rows_have_help() {
    use crate::frontend::logic::Category::*;
    use crate::frontend::options::{PlayerRow, Setting, sections::page_for};
    use crate::settings::MinimapContext::*;
    let caps = crate::settings::test_caps::native();
    for style in [UiStyle::Original, UiStyle::Custom] {
        let pages = [Gameplay, Player, Controls, Audio, Hud].map(|cat| (cat, page_for(cat, &caps, vec![], style)));
        let places = |setting| {
            pages
                .iter()
                .flat_map(|(cat, rows)| rows.iter().filter(move |r| r.setting == setting).map(move |_| *cat))
                .collect::<Vec<_>>()
        };
        let custom = style == UiStyle::Custom;
        for key in HudSetting::ALL {
            use HudSetting::*;
            let expected = match key {
                CameraShake | FovIntensity => Some(Player),
                Haptics => Some(Controls),
                MapOrientation => None,
                HudVolume | Sounds => custom.then_some(Audio),
                _ => custom.then_some(Hud),
            };
            assert_eq!(places(Setting::CustomHud(key)), expected.as_slice(), "{style:?}: {key:?}");
        }
        let panel = match style {
            UiStyle::Original => Player,
            _ => Hud,
        };
        for key in [
            Setting::ContextMinimap(FreeRoam),
            Setting::ContextMinimap(Race),
            Setting::Player(PlayerRow::RaceInformation),
            Setting::Player(PlayerRow::Leaderboard),
        ] {
            assert_eq!(places(key), [panel]);
        }
        for key in [Setting::SpeedUnits, Setting::Camera, Setting::Player(PlayerRow::Gauges)] {
            assert_eq!(places(key), [Player]);
        }
        assert_eq!(places(Setting::UiStyle), [Gameplay]);
        assert_eq!(places(Setting::Hud), [Gameplay]);
        assert_eq!(places(Setting::UiTheme), custom.then_some(Hud).as_slice());
        for key in [Setting::CustomHudSkin, Setting::HudLayout] {
            assert_eq!(places(key), (!custom).then_some(Gameplay).as_slice());
        }
        let hud = &pages[4].1;
        if !custom {
            assert!(hud.is_empty());
            continue;
        }
        let guidance = Setting::CustomHud(HudSetting::Guidance);
        assert_eq!(places(guidance), [Hud]);
        let titles: Vec<_> = hud.iter().filter(|r| r.setting.is_heading()).map(|r| r.title.text()).collect();
        assert_eq!(titles, ["Map", "Driving", "Accessibility"]);
        for r in hud.iter().filter(|r| !r.setting.is_heading()) {
            assert!(!crate::frontend::options_about::about(r.setting).is_empty(), "{:?}", r.setting);
        }
        let at = hud.iter().position(|r| r.setting == Setting::CustomHud(HudSetting::RaceInfo)).unwrap();
        assert_eq!(hud[at + 1].setting, Setting::Player(PlayerRow::RaceInformation));
        assert_eq!(hud[at + 2].setting, Setting::Player(PlayerRow::Leaderboard));
    }
}

#[test]
fn edited_detail_and_disabled_race_rows_keep_their_values() {
    use crate::frontend::options::{PlayerRow, Setting};
    let (mut s, mut changed) = defaults();
    s.ui_style = UiStyle::Custom;
    let before = s.player_rows;
    HudSetting::RaceInfo.step(&mut s, &mut changed, true);
    assert_eq!(HudSetting::Preset.data(&s), shown("Custom"));
    for key in [PlayerRow::RaceInformation, PlayerRow::Leaderboard] {
        assert!(!Setting::Player(key).step(&mut s, &mut changed, true));
    }
    assert_eq!(before, s.player_rows);
    HudSetting::Preset.step(&mut s, &mut changed, true);
    assert_eq!(HudSetting::Preset.data(&s), shown("Detailed"));
    assert!(s.hud_options.race_info);
    assert_eq!(Setting::UiTheme.data(&s), shown("Amber"));
    assert_eq!(HudSetting::Palette.data(&s), shown("Off"));
    HudSetting::Palette.step(&mut s, &mut changed, true);
    assert_eq!(HudSetting::Palette.data(&s), shown("Red-green"));
    assert_eq!(Settings::from(changed).hud_options.palette, HudPalette::Deuteranopia);
}

#[test]
fn gps_guidance_cycles_both_ways_even_with_the_map_hidden() {
    let (mut s, mut changed) = defaults();
    s.ui_style = UiStyle::Custom;
    s.hud_options.map_mode = MapMode::Off;
    let row = HudSetting::Guidance;
    assert!(row.enabled(&s));
    assert_eq!(row.data(&s), shown("Arrow"));
    for expected in [GpsGuidance::RoadTrail, GpsGuidance::Both, GpsGuidance::Off, GpsGuidance::Arrow] {
        assert!(row.step(&mut s, &mut changed, true));
        assert_eq!(s.gps_guidance, expected);
        assert_eq!(changed.gps_guidance, Some(expected));
        assert_eq!(s.hud_options.map_mode, MapMode::Off);
    }
    assert!(row.step(&mut s, &mut changed, false));
    assert_eq!(s.gps_guidance, GpsGuidance::Off);
}
