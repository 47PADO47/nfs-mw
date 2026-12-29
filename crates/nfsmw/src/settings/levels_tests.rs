use super::*;
use crate::settings::Partial;

fn enhanced() -> Settings {
    let mut settings = Settings::from(Partial::default());
    settings.renderer = RendererKind::Blackbox;
    settings.select_visual_style(VisualStyle::Enhanced);
    settings
}

#[test]
fn a_preset_sets_every_choice_and_one_choice_leaves_the_others() {
    let mut s = enhanced();
    for quality in Quality::ALL {
        s.select_overall_quality(quality);
        assert_eq!(s.overall_quality(), Some(quality));
        for group in Group::ALL {
            assert_eq!(s.level(group), Level::At(quality), "{group:?}");
        }
    }
    s.select_level(Group::Lamps, Some(Quality::Low));
    assert_eq!(s.level(Group::Lamps), Level::At(Quality::Low));
    assert_eq!(s.overall_quality(), None);
    for group in Group::ALL.into_iter().filter(|group| *group != Group::Lamps) {
        assert_eq!(s.level(group), Level::At(Quality::VeryHigh), "{group:?}");
    }
}

#[test]
fn a_choice_that_is_off_comes_back_and_a_tuned_value_reads_as_changed() {
    let before = enhanced();
    for group in Group::ALL.into_iter().filter(|group| group.has_off()) {
        let mut s = before;
        s.select_level(group, None);
        assert_eq!(s.level(group), Level::Off);
        s.select_level(group, Some(before.appearance.quality));
        assert_eq!(s, before, "{group:?}");
    }
    let mut s = before;
    s.appearance.lighting.shadow_distance += 1.0;
    assert_eq!(s.level(Group::Shadows), Level::Changed);
}

#[test]
fn a_lower_preset_never_asks_for_more_than_a_higher_one() {
    let mut s = enhanced();
    let mut last = (0, 0, 0, 0);
    for quality in Quality::ALL {
        s.select_overall_quality(quality);
        let light = s.appearance.lighting;
        let now = (
            light.shadow_resolution + light.shadow_detail_resolution,
            light.local_light_limit,
            light.local_shadow_count,
            light.parallax_steps,
        );
        assert!(now.0 >= last.0 && now.1 >= last.1 && now.2 >= last.2 && now.3 >= last.3, "{quality:?}");
        last = now;
    }
}

#[test]
fn the_presets_leave_taste_alone() {
    let mut s = enhanced();
    s.motion_blur_strength = 0.7;
    s.appearance.treatment_strength = Some(0.9);
    s.appearance.vignette = 0.6;
    s.set_night_brightness(0.6);
    s.appearance.lighting.surface_wear = 0.5;
    let taste = |s: &Settings| {
        let look = s.appearance;
        (
            s.motion_blur_strength,
            look.treatment_strength,
            look.vignette,
            s.night_brightness(),
            look.lighting.surface_wear,
        )
    };
    let own = taste(&s);
    for quality in Quality::ALL {
        s.select_overall_quality(quality);
        assert_eq!(taste(&s), own);
    }
    assert_eq!(own.3, Some(0.6));
}

#[test]
fn ray_tracing_is_what_is_traced_and_a_session_with_rays_counts_as_asked() {
    let mut s = enhanced();
    for mode in RayMode::ALL {
        s.select_rays(mode);
        assert_eq!(s.ray_mode(true), Some(mode));
        assert_eq!(s.ray_mode(false), Some(mode));
    }
    // A launcher that asks for rays, with a setting that says nothing of it.
    s.ray_tracing = RayTracingLevel::Off;
    assert_eq!((s.ray_mode(true), s.ray_mode(false)), (Some(RayMode::Paths), Some(RayMode::Off)));
    s.appearance.lighting.ray_car_reflections = false;
    assert_eq!(s.ray_mode(true), None);
}

#[test]
fn paths_are_a_mode_of_their_own_and_no_part_of_the_quality() {
    let mut s = enhanced();
    s.select_overall_quality(Quality::VeryHigh);
    s.select_rays(RayMode::Everything);
    assert_eq!(s.appearance.lighting.diffuse_bounces, 1, "a profile without the setting reads the same");
    s.select_rays(RayMode::Paths);
    assert_eq!(s.overall_quality(), Some(Quality::VeryHigh));
    for quality in Quality::ALL {
        s.select_overall_quality(quality);
        assert_eq!(s.ray_mode(true), Some(RayMode::Paths));
    }
    s.appearance.lighting.diffuse_bounces = 2;
    assert_eq!(s.ray_mode(true), None);
    s.appearance.lighting.bounce_light = false;
    assert_eq!(s.ray_mode(true), Some(RayMode::Shadows));
}
