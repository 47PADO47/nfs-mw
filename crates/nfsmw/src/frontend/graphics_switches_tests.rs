use super::*;
use crate::frontend::graphics_page::PageSetting;
use crate::frontend::options::{Setting, shown};
use crate::settings::{look, test_caps};

const ALL: [Switch; 13] = [
    Switch::RayReconstruction,
    Switch::RayReflections,
    Switch::RayShadows,
    Switch::BounceLight,
    Switch::RayTextures,
    Switch::DrawDistance,
    Switch::SoftShadows,
    Switch::ContactShadows,
    Switch::WetRoads,
    Switch::RoadReflections,
    Switch::SunShafts,
    Switch::LitFog,
    Switch::HighlightRollOff,
];

fn rtx() -> Capabilities {
    let mut caps = test_caps::native();
    caps.upscalers.insert(Upscaler::Dlss);
    caps.ray_tracing = RtSupport::Available { denoiser: Some(Denoiser::DlssRr) };
    caps
}

fn on(rays: RaySession) -> Running {
    Running { caps: rtx(), rays, hdr: false, hdr_output: false }
}

#[test]
fn a_new_player_can_turn_on_ray_reconstruction_and_sees_what_it_needs() {
    let row = Setting::Page(PageSetting::Switch(Switch::RayReconstruction));
    let (mut s, mut changed, running) = (look::standard(), Partial::default(), on(RaySession::On));
    s.upscaler = UpscaleMode::Auto;
    s.appearance.lighting.ray_sun_shadows = false;
    assert!(!row.advance_on(&mut s, &mut changed, true, &running));
    let help = crate::frontend::options_about::help(row, &s, &running);
    assert!(help.starts_with("Turn on RT sun shadows first."), "{help}");
    s.appearance.lighting.ray_sun_shadows = true;
    let before = s.appearance.ray_reconstruction.enabled;
    assert!(row.advance_on(&mut s, &mut changed, true, &running), "Auto took DLSS");
    assert_ne!(s.appearance.ray_reconstruction.enabled, before);
    assert_eq!(s.upscaler, UpscaleMode::Auto);
}

#[test]
fn bounce_light_cycles_in_both_directions_and_saves_the_mode() {
    let (mut s, mut changed) = (look::standard(), Partial::default());
    let row = Setting::Page(PageSetting::Switch(Switch::BounceLight));
    assert_eq!(s.appearance.lighting.bounce_light, BounceLightMode::Off);
    assert!(!row.advance_on(&mut s, &mut changed, true, &on(RaySession::Unsupported)));
    s.ray_tracing = RayTracingLevel::Off;
    assert!(!row.advance_on(&mut s, &mut changed, true, &on(RaySession::Off)));
    let mut text = String::new();
    for (forward, name, mode) in [
        (true, "Performance", BounceLightMode::Performance),
        (true, "Quality", BounceLightMode::Quality),
        (true, "Off", BounceLightMode::Off),
        (false, "Quality", BounceLightMode::Quality),
        (false, "Performance", BounceLightMode::Performance),
        (false, "Off", BounceLightMode::Off),
    ] {
        assert!(row.advance_on(&mut s, &mut changed, forward, &on(RaySession::On)));
        assert_eq!(Switch::BounceLight.data(&s), shown(name));
        assert_eq!(s.ray_tracing, RayTracingLevel::High);
        text = crate::settings::write::merge(&text, &changed).unwrap();
        let read: Settings = crate::settings::file::parse(&text, "test").or(look::layer()).into();
        assert_eq!(read.appearance.lighting.bounce_light, mode);
    }
    s.select_rays(crate::settings::levels::RayMode::Everything);
    assert_eq!(s.appearance.lighting.bounce_light, BounceLightMode::Quality);
}

#[test]
fn every_switch_changes_something_and_saves_all_of_it() {
    for switch in ALL {
        let (mut s, mut changed) = (look::standard(), Partial::default());
        let before = s;
        switch.step(&mut s, &mut changed, false);
        assert_ne!(s, before, "{switch:?}");
        assert_ne!(switch.data(&s), switch.data(&before), "{switch:?}");
        let text = crate::settings::write::merge("", &changed).unwrap();
        let read: Settings = crate::settings::file::parse(&text, "test").or(look::layer()).into();
        assert_eq!(read, s, "{switch:?}");
    }
}

#[test]
fn a_pc_sees_only_what_it_can_run() {
    let shown = |caps: &Capabilities| ALL.into_iter().filter(|switch| switch.shown(caps)).count();
    assert_eq!(shown(&rtx()), ALL.len());
    let mut amd = rtx();
    amd.upscalers.remove(Upscaler::Dlss);
    assert!(!Switch::RayReconstruction.shown(&amd) && Switch::RayShadows.shown(&amd));
    let mut without_files = rtx();
    without_files.ray_tracing = RtSupport::Available { denoiser: Some(Denoiser::BuiltIn) };
    assert!(!Switch::RayReconstruction.shown(&without_files));
    assert!(!Switch::RayShadows.shown(&test_caps::native()), "no ray queries");
}

#[test]
fn ray_reconstruction_needs_dlss_and_traced_shadows() {
    let mut s = look::standard();
    s.upscaler = UpscaleMode::Dlss;
    s.appearance.lighting.ray_sun_shadows = false;
    assert!(Switch::RayReconstruction.missing(&s, &on(RaySession::On)).is_some());
    s.appearance.lighting.ray_sun_shadows = true;
    assert!(Switch::RayReconstruction.missing(&s, &on(RaySession::On)).is_none());
    s.upscaler = UpscaleMode::Fsr3;
    assert!(Switch::RayReconstruction.missing(&s, &on(RaySession::On)).is_some());
    assert!(Switch::RayShadows.missing(&s, &on(RaySession::Unsupported)).is_some());
}

#[test]
fn a_ray_switched_on_in_a_session_a_launcher_started_lasts() {
    let (mut s, mut changed) = (look::standard(), Partial::default());
    s.ray_tracing = RayTracingLevel::Off;
    s.appearance.lighting.ray_sun_shadows = false;
    assert!(Switch::RayShadows.missing(&s, &on(RaySession::Off)).is_some(), "ray tracing comes first");
    assert!(Switch::RayShadows.missing(&s, &on(RaySession::On)).is_none());
    Switch::RayShadows.step(&mut s, &mut changed, true);
    assert_eq!(changed.ray_tracing, Some(RayTracingLevel::High));
    let mut changed = Partial::default();
    Switch::RayShadows.step(&mut s, &mut changed, true);
    assert_eq!((s.appearance.lighting.ray_sun_shadows, changed.ray_tracing), (false, None));
}

#[test]
fn the_draw_distance_goes_round_and_names_a_mix() {
    let (mut s, mut changed) = (look::standard(), Partial::default());
    s.detail.set_draw_distance(DrawDistance::Full);
    for name in ["1×", "1.5×", "2×", "Full"] {
        Switch::DrawDistance.step(&mut s, &mut changed, true);
        assert_eq!(Switch::DrawDistance.data(&s), shown(name));
    }
    s.detail.set_draw_distance(DrawDistance::ALL[0]);
    s.detail.visibility_range = crate::settings::detail::DetailRange::Double;
    assert_eq!(Switch::DrawDistance.data(&s), shown("Custom"));
}

#[test]
fn the_highlight_roll_off_says_where_it_does_nothing() {
    use crate::settings::appearance::colour::Look;
    let mut s = look::standard();
    let mut running = on(RaySession::Off);
    let missing = |s: &Settings, running: &Running| Switch::HighlightRollOff.missing(s, running);
    for look in Look::ALL {
        s.select_colour_look(look);
        let need = match look {
            Look::Original | Look::Subtle => None,
            _ => Some(Need::VisualTreatment),
        };
        assert_eq!(missing(&s, &running), need, "{look}");
    }
    s.select_colour_look(Look::Original);
    running.hdr_output = true;
    assert_eq!(missing(&s, &running), Some(Need::NoHdr));
}
