//! What the renderer runs with, the performance trace, and how much of the original's look is covered.
use super::kit;
use super::*;

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &Settings) {
    lab.recorder.show(ui);
    kit::heading(ui, "Renderer");
    if let Some(caps) = lab.caps {
        kit::stat(ui, "Renderer", caps.renderer);
        let ([ow, oh], [rw, rh]) = (lab.output_size, lab.render_size);
        kit::stat(ui, "Picture", &format!("{ow}×{oh}, drawn at {rw}×{rh}"));
        for downgrade in blackbox_gfx::resolve(&settings.graphics(), &caps).downgrades {
            kit::warn(ui, &format!("{}: {}", downgrade.setting, downgrade.reason));
        }
    }
    if !super::view::blackbox(lab, settings) {
        return;
    }
    light(ui, lab);
    kit::group(ui, "Coverage of the original's look", |ui| {
        kit::note(ui, crate::settings::appearance::registry::REFERENCE_POLICY);
        for feature in crate::settings::appearance::registry::FEATURES {
            kit::stat(ui, feature.name, feature.coverage);
            kit::note(ui, &format!("{} Remaining: {}", feature.origin, feature.gap));
        }
    });
}

/// One part of the light drawn on its own, and what the shadows cost.
fn light(ui: &mut egui::Ui, lab: &mut GraphicsLab) {
    kit::heading(ui, "Light and shadow");
    let views = [
        LightingDebug::Off,
        LightingDebug::SunVisibility,
        LightingDebug::AmbientVisibility,
        LightingDebug::Cascades,
        LightingDebug::ShadowBlockers,
        LightingDebug::ShadowPenumbra,
    ];
    let name = |view: &LightingDebug| match view {
        LightingDebug::Off => "The picture".to_owned(),
        LightingDebug::SunVisibility => "Sun".to_owned(),
        LightingDebug::AmbientVisibility => "Ambient occlusion".to_owned(),
        LightingDebug::Cascades => "Shadow maps".to_owned(),
        LightingDebug::ShadowBlockers => "Shadow casters".to_owned(),
        LightingDebug::ShadowPenumbra => "Shadow softness".to_owned(),
    };
    let help =
        "White is lit, black is shade. Casters and softness: white is 8 casters or 8 shadow pixels. Never saved.";
    kit::pick_named(ui, "Debug view", &mut lab.options.lighting_debug, &views, LightingDebug::Off, name, help);
    let stats = &lab.stats;
    kit::stat(
        ui,
        "Shadow maps",
        &format!("{} maps, {} MiB, {} reused", stats.cascades, stats.map_mib, stats.shadow_cached_cascades),
    );
    kit::stat(ui, "Shadow drawing", &format!("{} draws, {:.2} ms CPU", stats.shadow_draws, stats.shadow_cpu_ms));
    let Some(frame) = stats.gpu_frame_ms else {
        kit::stat(ui, "GPU time", "not measured");
        return;
    };
    let ms = |part: Option<f32>| format!("{:.2} ms", part.unwrap_or(0.0));
    kit::stat(ui, "GPU time", &format!("{frame:.2} ms"));
    kit::stat(ui, "Of it, sun shadows", &ms(stats.gpu_shadow_ms));
    kit::stat(ui, "Of it, contact shadows", &ms(stats.gpu_contact_ms));
    kit::stat(ui, "Of it, ambient occlusion", &ms(stats.gpu_ao_ms));
}
