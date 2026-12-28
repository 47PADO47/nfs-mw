use super::*;
use crate::frontend::options::shown;
use crate::settings::{look, test_caps};

const ALL: [Switch; 12] = [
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
];

fn rtx() -> Capabilities {
    let mut caps = test_caps::native();
    caps.upscalers.insert(Upscaler::Dlss);
    caps.ray_tracing = RtSupport::Available { denoiser: Some(Denoiser::DlssRr) };
    caps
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
    assert!(!Switch::RayReconstruction.enabled(&s, RaySession::On));
    s.appearance.lighting.ray_sun_shadows = true;
    assert!(Switch::RayReconstruction.enabled(&s, RaySession::On));
    s.upscaler = UpscaleMode::Fsr3;
    assert!(!Switch::RayReconstruction.enabled(&s, RaySession::On));
    assert!(!Switch::RayShadows.enabled(&s, RaySession::Unsupported));
}

#[test]
fn a_ray_switched_on_in_a_session_a_launcher_started_lasts() {
    let (mut s, mut changed) = (look::standard(), Partial::default());
    s.ray_tracing = RayTracingLevel::Off;
    s.appearance.lighting.ray_sun_shadows = false;
    assert!(!Switch::RayShadows.enabled(&s, RaySession::Off), "ray tracing comes first");
    assert!(Switch::RayShadows.enabled(&s, RaySession::On));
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
