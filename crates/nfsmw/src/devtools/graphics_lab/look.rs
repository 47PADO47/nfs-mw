//! The picture as a whole: exposure, bloom, and the original's colour treatment.
use super::kit::{self, Fmt};
use super::*;
use crate::settings::appearance::film::Film;

/// The strength an effect starts with when it is switched on.
const FIRST_STRENGTH: f32 = 0.3;

pub(super) fn show(ui: &mut egui::Ui, settings: &mut Settings) {
    let d = profiles::defaults(settings);
    kit::heading(ui, "Exposure and bloom");
    let tones = [PostTonemap::Off, PostTonemap::Aces];
    let help = "Fits bright light into the picture. HDR output uses its own.";
    kit::pick(ui, "Tone mapping", &mut settings.post_tonemap, &tones, d.post_tonemap, help);
    let value = &mut settings.appearance.auto_exposure;
    kit::toggle(ui, "Auto exposure", value, d.appearance.auto_exposure, "Adapts to dark and bright places.");
    let blooms = [PostBloom::Off, PostBloom::Low, PostBloom::Medium, PostBloom::High];
    kit::pick(ui, "Bloom", &mut settings.post_bloom, &blooms, d.post_bloom, "Glow around everything bright.");
    let modern = settings.appearance.style != crate::settings::VisualStyle::OriginalPc;
    kit::needs(ui, modern, "Not in the Original PC style.", |ui| {
        let (o, d) = (&mut settings.appearance.optics, &d.appearance.optics);
        let help = "Light scattered by a lens: small and natural.";
        strength(ui, "Lens bloom", &mut o.physical_bloom, d.physical_bloom, help);
        strength(ui, "Sun glare", &mut o.sun_glare, d.sun_glare, "When you look into the sun.");
    });
    let help = "Darker corners. Not drawn with DLSS frame generation.";
    let value = &mut settings.appearance.vignette;
    kit::slider(ui, "Vignette", value, 0.0..=1.0, d.appearance.vignette, Fmt::NUMBER, help);
    film(ui, settings);
    treatment(ui, settings, &d);
}

/// The film camera: a shortcut for all of it, and a strength for each. All off by default.
pub(super) fn film(ui: &mut egui::Ui, settings: &mut Settings) {
    kit::heading(ui, "Film camera");
    let straight = settings.frame_generation == crate::settings::FrameGeneration::default();
    let film = &mut settings.appearance.film;
    let mut on = film.is_on();
    let help = "Sets the three below to a light film look. The HUD and the menus stay clean.";
    if kit::toggle(ui, "Cinematic", &mut on, false, help) {
        *film = match on {
            true => Film::CINEMATIC,
            false => Film::default(),
        };
    }
    let help = "Fine moving noise, as on film. 0 is off.";
    kit::slider(ui, "Film grain", &mut film.grain, 0.0..=1.0, 0.0, Fmt::NUMBER, help);
    kit::needs(ui, straight, "Not with frame generation.", |ui| {
        let help = "Bends the picture a little, as a wide lens does. 0 is off.";
        kit::slider(ui, "Lens distortion", &mut film.lens, 0.0..=1.0, 0.0, Fmt::NUMBER, help);
        let help = "Red and blue edges far from the middle of the picture. 0 is off.";
        kit::slider(ui, "Colour fringes", &mut film.fringe, 0.0..=1.0, 0.0, Fmt::NUMBER, help);
    });
}

/// An effect whose strength of zero is off.
fn strength(ui: &mut egui::Ui, label: &str, value: &mut f32, default: f32, help: &str) {
    let mut on = *value > 0.0;
    if kit::toggle(ui, label, &mut on, default > 0.0, help) {
        *value = match on {
            true if default > 0.0 => default,
            true => FIRST_STRENGTH,
            false => 0.0,
        };
    }
    if on {
        kit::slider(ui, &format!("{label} strength"), value, 0.0..=1.0, None, Fmt::NUMBER, "");
    }
}

/// The original's yellow look.
fn treatment(ui: &mut egui::Ui, settings: &mut Settings, d: &Settings) {
    kit::heading(ui, "Visual treatment");
    let all = [VisualTreatment::Off, VisualTreatment::Low, VisualTreatment::High, VisualTreatment::Reference];
    let name = |treatment: &VisualTreatment| match treatment {
        VisualTreatment::Low => "Subtle".to_owned(),
        VisualTreatment::High => "Original".to_owned(),
        VisualTreatment::Reference => "Mod".to_owned(),
        _ => "Off".to_owned(),
    };
    let help = "The colours the original gives the city by day. Mod uses the curves of the reference mod.";
    let value = &mut settings.visual_treatment;
    if kit::pick_named(ui, "Colours", value, &all, d.visual_treatment, name, help) {
        settings.appearance.treatment_strength = None;
    }
    let mut strength = settings.appearance.treatment_strength.unwrap_or_else(|| settings.visual_treatment.strength());
    let default = settings.visual_treatment.strength();
    if kit::slider(ui, "Strength", &mut strength, 0.0..=1.0, default, Fmt::NUMBER, "") {
        settings.appearance.treatment_strength = (strength != default).then_some(strength);
    }
}
