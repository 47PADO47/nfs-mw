use super::super::tests::{choose, click, pass};
use super::*;
use crate::devtools::kit::driver;

fn open() -> (egui::Context, GraphicsLab, Settings) {
    let lab = GraphicsLab {
        open: true,
        profile_path: None,
        stats: ExperimentStats { supported: true, ..Default::default() },
        ..Default::default()
    };
    (egui::Context::default(), lab, crate::settings::look::standard())
}

#[test]
fn the_developer_pages_are_hidden_until_they_are_asked_for_and_the_search_finds_them() {
    let (ctx, mut lab, mut s) = open();
    pass(&ctx, &mut lab, &mut s, vec![]);
    let shapes = pass(&ctx, &mut lab, &mut s, vec![]);
    let texts = driver::texts(&shapes);
    assert!(texts.contains(&"Video") && texts.contains(&"Advanced") && !texts.contains(&"Diagnostics"), "{texts:?}");
    kit::search_for(&ctx, "parallax");
    let shapes = pass(&ctx, &mut lab, &mut s, vec![]);
    assert!(!driver::texts(&shapes).contains(&"Nothing matches."));
    kit::search_for(&ctx, "");
    lab.developer = true;
    pass(&ctx, &mut lab, &mut s, vec![]);
    let shapes = pass(&ctx, &mut lab, &mut s, vec![]);
    assert!(driver::texts(&shapes).contains(&"Diagnostics"));
}

#[test]
fn opening_the_simple_pages_changes_nothing_and_a_choice_reaches_the_renderer() {
    let (ctx, mut lab, mut s) = open();
    let before = s;
    pass(&ctx, &mut lab, &mut s, vec![]);
    click(&ctx, &mut lab, &mut s, "Advanced");
    pass(&ctx, &mut lab, &mut s, vec![]);
    assert_eq!(s, before);
    choose(&ctx, &mut lab, &mut s, "Local light quality", "Low");
    assert_eq!(s.level(Group::Lamps), Level::At(Quality::Low));
    assert_eq!(s.level(Group::Shadows), Level::At(Quality::VeryHigh));
}

#[test]
fn bounce_light_choice_reaches_both_panels() {
    use blackbox_gfx::BounceLightMode;
    let (ctx, mut lab, mut s) = open();
    lab.caps = Some(blackbox_gfx::Capabilities::mock_dlss("blackbox", blackbox_gfx::GraphicsApi::Vulkan));
    lab.rays = blackbox_render::RaySession::On;
    pass(&ctx, &mut lab, &mut s, vec![]);
    click(&ctx, &mut lab, &mut s, "Advanced");
    choose(&ctx, &mut lab, &mut s, "RT global illumination", "Performance");
    assert_eq!(s.appearance.lighting.bounce_light, BounceLightMode::Performance);
    lab.developer = true;
    pass(&ctx, &mut lab, &mut s, vec![]);
    click(&ctx, &mut lab, &mut s, "Lighting");
    choose(&ctx, &mut lab, &mut s, "RT global illumination", "Quality");
    assert_eq!(s.appearance.lighting.bounce_light, BounceLightMode::Quality);
    choose(&ctx, &mut lab, &mut s, "RT global illumination", "Off");
    assert_eq!(s.appearance.lighting.bounce_light, BounceLightMode::Off);
}

#[test]
fn a_player_finds_upscaling_and_ray_tracing_without_the_developer_pages() {
    let (ctx, mut lab, mut s) = open();
    lab.caps = Some(blackbox_gfx::Capabilities::mock_dlss("blackbox", blackbox_gfx::GraphicsApi::Vulkan));
    lab.rays = blackbox_render::RaySession::On;
    let before = s;
    let expected: [(&str, &[&str]); 2] = [
        ("Video", &["Upscaler", "Upscale quality", "Ray Reconstruction", "VSync", "Frame limit", "Frame generation"]),
        ("Advanced", &["Shadow quality", "Traffic range", "Draw distance", "RT car reflections", "RT sun shadows"]),
    ];
    for (page, rows) in expected {
        pass(&ctx, &mut lab, &mut s, vec![]);
        click(&ctx, &mut lab, &mut s, page);
        pass(&ctx, &mut lab, &mut s, vec![]);
        let shapes = pass(&ctx, &mut lab, &mut s, vec![]);
        let texts = driver::texts(&shapes);
        for row in rows {
            assert!(texts.contains(row), "{row} on {page}: {texts:?}");
        }
        assert!(!lab.developer);
    }
    assert_eq!(s, before, "looking changes nothing");
}
