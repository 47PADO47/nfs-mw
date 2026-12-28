use super::*;
use crate::frontend::options::shown;
use crate::settings::{WindowMode, look};

fn fresh() -> (Settings, Partial) {
    (look::standard(), Partial::default())
}

/// What the settings are when the changes a row recorded are read back over the look.
fn reread(changed: &Partial) -> Settings {
    let text = crate::settings::write::merge("", changed).unwrap();
    crate::settings::file::parse(&text, "test").or(look::layer()).into()
}

#[test]
fn every_row_saves_what_it_changed() {
    let rows = [
        PageSetting::Level(Group::Shadows),
        PageSetting::Level(Group::Reflections),
        PageSetting::Level(Group::Lamps),
        PageSetting::Level(Group::Surface),
        PageSetting::Level(Group::Ambient),
        PageSetting::Level(Group::World),
        PageSetting::Level(Group::Car),
        PageSetting::MotionBlur,
        PageSetting::MotionBlurStrength,
        PageSetting::NightBrightness,
        PageSetting::Colours,
        PageSetting::ColourStrength,
        PageSetting::Bloom,
        PageSetting::Vignette,
        PageSetting::Wear,
        PageSetting::RainOnLens,
        PageSetting::TailTrails,
        PageSetting::Resolution,
        PageSetting::Monitor,
        PageSetting::Reflex,
        PageSetting::HdrBrightness,
    ];
    for row in rows {
        let (mut s, mut changed) = fresh();
        if row == PageSetting::Resolution {
            // Borderless, as a new profile starts, always has the size of the desktop.
            assert!(!row.step(&mut s, &mut changed, false));
            s.window_mode = WindowMode::Windowed;
            changed.window_mode = Some(s.window_mode);
        }
        assert!(row.step(&mut s, &mut changed, false), "{row:?}");
        assert_eq!(reread(&changed), s, "{row:?}");
    }
}

#[test]
fn the_motion_blur_row_steps_through_the_styles_and_each_has_its_own_strength() {
    let (mut s, mut changed) = fresh();
    s.modern_blur = Default::default();
    changed.modern_blur = Some(s.modern_blur);
    let (row, strength) = (PageSetting::MotionBlur, PageSetting::MotionBlurStrength);
    assert_eq!((row.data(&s), strength.data(&s)), (shown("Original"), shown("20%")));
    row.step(&mut s, &mut changed, true);
    assert_eq!((row.data(&s), strength.data(&s)), (shown("Modern"), shown("50%")));
    strength.step(&mut s, &mut changed, true);
    assert_eq!((s.modern_blur.strength, s.motion_blur_strength), (0.6, 0.2));
    assert_eq!(reread(&changed), s);
    row.step(&mut s, &mut changed, true);
    assert_eq!((row.data(&s), strength.enabled(&s)), (shown("Off"), false));
    row.step(&mut s, &mut changed, true);
    assert_eq!((row.data(&s), strength.data(&s)), (shown("Original"), shown("20%")));
    s.motion_blur_strength = 2.0;
    strength.step(&mut s, &mut changed, true);
    assert_eq!(s.motion_blur_strength, 2.0, "a stronger blur from F8 is not cut by a step up");
}

#[test]
fn a_quality_row_steps_from_ones_own_values_to_the_presets_level() {
    let (mut s, mut changed) = fresh();
    let row = PageSetting::Level(Group::Lamps);
    assert_eq!(row.data(&s), shown("Ultra"));
    s.appearance.lighting.local_light_limit -= 1;
    assert_eq!(row.data(&s), shown("Custom"));
    row.step(&mut s, &mut changed, true);
    assert_eq!(row.data(&s), shown("Ultra"));
    row.step(&mut s, &mut changed, true);
    assert_eq!(row.data(&s), shown("Low"), "lamps have no off");
    assert_eq!(GraphicsSetting::Quality.data(&s), shown("Ultra, changed"));
}

#[test]
fn two_levels_that_are_the_same_do_not_hold_a_row() {
    for group in Group::ALL.into_iter().filter(|group| *group != Group::Effects) {
        for forward in [false, true] {
            let (mut s, mut changed) = fresh();
            let mut seen = Vec::new();
            for _ in 0..5 {
                assert!(PageSetting::Level(group).step(&mut s, &mut changed, forward), "{group:?}");
                seen.push(s.level(group));
            }
            assert!(seen.contains(&crate::settings::levels::Level::At(Quality::Low)), "{group:?} {forward}");
        }
    }
}

#[test]
fn the_original_look_and_back_keeps_what_was_tuned() {
    let (mut s, mut changed) = fresh();
    s.appearance.lighting.sky_strength = 0.41;
    s.appearance.vignette = 0.6;
    let own = s;
    let row = PageSetting::Look;
    assert_eq!(row.data(&s), shown("Enhanced"));
    row.step(&mut s, &mut changed, true);
    assert_eq!(row.data(&s), shown("Original PC"));
    assert!(!PageSetting::Bloom.enabled(&s));
    s.appearance.display.scene_white_nits = 300.0;
    row.step(&mut s, &mut changed, true);
    assert_eq!(s.appearance.display.scene_white_nits, 300.0, "the screen is not part of the look");
    s.appearance.display = own.appearance.display;
    assert_eq!(s, own);
}

#[test]
fn ray_tracing_says_when_it_waits_for_a_restart() {
    let (s, _) = fresh();
    assert_eq!(rays(&s, RaySession::Unsupported), shown("Unavailable"));
    assert_eq!(rays(&s, RaySession::On), shown("Reflections"));
    assert_eq!(rays(&s, RaySession::Off), shown("Reflections (Restart)"));
}
