//! Lighting: the cars, the world, ambient occlusion, and the lamps of the city.
use super::kit::{self, Fmt};
use super::*;

pub(super) mod car;
pub(super) mod dependencies;
mod local;
pub(super) mod shadows;

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    kit::needs(ui, lab.stats.supported, "Needs the native Vulkan or DX12 renderer.", |ui| {
        car::show(ui, lab, settings);
        world(ui, lab, settings);
        occlusion(ui, lab, settings);
        local::show(ui, lab, settings);
    });
}

pub(super) fn bounce(ui: &mut egui::Ui, o: &mut RenderExperiments, d: &RenderExperiments) {
    kit::pick_named(
        ui,
        "RT global illumination",
        &mut o.bounce_light,
        &blackbox_gfx::BounceLightMode::ALL,
        d.bounce_light,
        crate::frontend::graphics_switches::bounce_name,
        &crate::i18n::t!("options-about-bounce-light"),
    );
}

fn world(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &Settings) {
    let d = profiles::defaults(settings).appearance.lighting;
    let rays = lab.missing_switch(settings, Switch::BounceLight);
    let o = &mut lab.options;
    kit::heading(ui, "World");
    let help = "Blue light from the sky and warm light from the ground in place of one flat ambient. Lets light into trees and hedges.";
    kit::toggle(ui, "Directional ambient light", &mut o.world_skylight, d.world_skylight, help);
    kit::needs(ui, o.world_skylight, "Turn on Directional ambient light.", |ui| {
        let help = "0 keeps the flat ambient, 1 is the full effect.";
        let value = &mut o.world_skylight_strength;
        kit::slider(ui, "Directional ambient strength", value, 0.0..=1.0, d.world_skylight_strength, Fmt::NUMBER, help);
    });
    if o.world_skylight && o.shadow_projection.is_some() {
        kit::warn(ui, "Directional ambient light needs the Enhanced style or the cascade shadow system.");
    }
    rule(ui, rays, |ui| {
        bounce(ui, o, &d);
        if o.bounce_light.enabled() {
            let value = &mut o.bounce_light_strength;
            kit::slider(ui, "RT GI strength", value, 0.0..=1.0, d.bounce_light_strength, Fmt::NUMBER, "");
            let help = "How much sun and lamp light a surface passes on.";
            kit::slider(
                ui,
                "RT GI direct light",
                &mut o.bounce_light_sun,
                0.0..=8.0,
                d.bounce_light_sun,
                Fmt::TIMES,
                help,
            );
            let help = "The least light a closed-in corner keeps.";
            kit::slider(
                ui,
                "RT GI minimum light",
                &mut o.bounce_light_floor,
                0.0..=1.0,
                d.bounce_light_floor,
                Fmt::NUMBER,
                help,
            );
        }
    });
}

/// Ambient occlusion: the shade in corners and under cars.
fn occlusion(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let d = profiles::defaults(settings);
    kit::heading(ui, "Ambient occlusion");
    kit::needs(ui, lab.caps.is_none_or(|caps| caps.ambient_occlusion), "This renderer has none.", |ui| {
        let all = [AoQuality::Off, AoQuality::Low, AoQuality::Medium, AoQuality::High];
        let help = "Soft shade in corners and under cars. Sunlight and reflections stay as they are.";
        kit::pick(ui, "Quality", &mut settings.ao, &all, d.ao, help);
        kit::needs(ui, settings.ao != AoQuality::Off, "Ambient occlusion is off.", |ui| {
            let value = &mut settings.ao_intensity.0;
            kit::slider(ui, "Strength", value, 0..=100, d.ao_intensity.0, Fmt::PERCENT, "");
            let help = "The temporal method works at half resolution over several frames; the others within one.";
            kit::pick(ui, "Method", &mut settings.ao_method, &crate::settings::AoMethod::ALL, d.ao_method, help);
            let directional = lab.options.shadow_projection.is_none()
                && lab.options.world_skylight
                && settings.ao_intensity.0 > 0
                && settings.ao_method.is_xe();
            kit::needs(ui, directional, "Needs an XeGTAO method and Directional ambient light.", |ui| {
                let help = "Turns sky and ground light towards the open side of a corner.";
                let default = d.appearance.lighting.bent_normal_ao;
                kit::toggle(ui, "Bent normals", &mut lab.options.bent_normal_ao, default, help);
            });
            let help = "Smoother shade from far samples. Off compares with the plain depth.";
            kit::toggle(ui, "Depth-prefiltered AO", &mut settings.ao_depth_mips, d.ao_depth_mips, help);
            kit::toggle(
                ui,
                "Split-screen comparison",
                &mut settings.ao_compare,
                false,
                "With and without, side by side.",
            );
        });
    });
}
