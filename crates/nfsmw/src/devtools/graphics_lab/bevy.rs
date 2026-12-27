//! Bevy exposes its own supported settings, retaining hidden Black Box requests.
use super::kit;
use super::*;

pub(super) fn show(ui: &mut egui::Ui, tab: profiles::Tab, lab: &GraphicsLab, settings: &mut Settings) {
    let d = profiles::defaults(settings);
    let Some(caps) = lab.caps else {
        kit::note(ui, "Waiting for the renderer.");
        return;
    };
    match tab {
        profiles::Tab::Look => {
            let aa: Vec<_> = [
                (PostAa::Off, blackbox_gfx::Antialiasing::Off),
                (PostAa::Fxaa, blackbox_gfx::Antialiasing::Fxaa),
                (PostAa::Smaa, blackbox_gfx::Antialiasing::Smaa),
                (PostAa::Taa, blackbox_gfx::Antialiasing::Taa),
            ]
            .into_iter()
            .filter(|(_, aa)| caps.antialiasing.contains(*aa))
            .map(|(aa, _)| aa)
            .collect();
            kit::pick(ui, "AA", &mut settings.post_aa, &aa, d.post_aa, "");
            let tone: Vec<_> =
                [(PostTonemap::Off, blackbox_gfx::Tonemap::Off), (PostTonemap::Aces, blackbox_gfx::Tonemap::Aces)]
                    .into_iter()
                    .filter(|(_, tone)| caps.tonemaps.contains(*tone))
                    .map(|(tone, _)| tone)
                    .collect();
            kit::pick(ui, "Tone mapping", &mut settings.post_tonemap, &tone, d.post_tonemap, "");
        }
        profiles::Tab::Shadows => {
            kit::pick(ui, "Sun shadows", &mut settings.shadows, &crate::settings::ShadowQuality::ALL, d.shadows, "");
            if caps.ray_tracing.is_available() {
                use crate::settings::RayTracingLevel as Rt;
                kit::pick(
                    ui,
                    "Ray tracing",
                    &mut settings.ray_tracing,
                    &[Rt::Off, Rt::Low, Rt::Medium, Rt::High],
                    d.ray_tracing,
                    "",
                );
                kit::note(ui, "Ray tracing changes at the next start.");
            }
        }
        profiles::Tab::Materials => {
            kit::pick(
                ui,
                "Texture filtering",
                &mut settings.texture_filtering,
                &crate::settings::TextureFiltering::ALL,
                d.texture_filtering,
                "",
            );
            if caps.local_reflections {
                kit::pick(ui, "Reflections", &mut settings.reflections, &ReflectionQuality::ALL, d.reflections, "");
            }
        }
        profiles::Tab::Lighting if caps.ambient_occlusion => {
            kit::pick(ui, "Ambient occlusion", &mut settings.ao, &AoQuality::ALL, d.ao, "");
        }
        _ => kit::note(ui, "Not in this renderer."),
    }
}

pub(super) fn reset(tab: profiles::Tab, settings: &mut Settings) {
    let defaults = profiles::defaults(settings);
    match tab {
        profiles::Tab::Look => {
            settings.post_aa = defaults.post_aa;
            settings.post_tonemap = defaults.post_tonemap;
        }
        profiles::Tab::Shadows => settings.shadows = defaults.shadows,
        profiles::Tab::Materials => {
            settings.texture_filtering = defaults.texture_filtering;
            settings.reflections = defaults.reflections;
        }
        profiles::Tab::Lighting => settings.ao = defaults.ao,
        _ => {}
    }
}
