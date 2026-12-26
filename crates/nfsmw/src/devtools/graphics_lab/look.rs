//! The picture as a whole: exposure, bloom, and the colour look.
use super::kit::{self, Fmt};
use super::*;
use crate::settings::appearance::colour::{Look, NewLook};
use crate::settings::appearance::film::Film;

/// The strength an effect starts with when it is switched on.
const FIRST_STRENGTH: f32 = 0.3;

pub(super) fn show(ui: &mut egui::Ui, settings: &mut Settings) {
    let d = profiles::defaults(settings);
    kit::heading(ui, "Colours");
    colours(ui, settings, &d);
    kit::heading(ui, "Exposure and bloom");
    let own_curve = settings.appearance.colour.modern_look != NewLook::None;
    kit::needs(ui, !own_curve, "The colour look has a curve of its own.", |ui| {
        let tones = [PostTonemap::Off, PostTonemap::Aces];
        let help = "Fits bright light into the picture. HDR output uses its own.";
        kit::pick(ui, "Tone mapping", &mut settings.post_tonemap, &tones, d.post_tonemap, help);
    });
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

/// The colours of the whole picture: one list, a strength, and the lift of the nights.
pub(super) fn colours(ui: &mut egui::Ui, settings: &mut Settings, d: &Settings) {
    let name = |look: &Look| {
        match look {
            Look::Original => "Original",
            Look::Subtle => "MW subtle",
            Look::Untouched => "Untouched",
            Look::Natural => "Natural",
            Look::Modern => "Modern",
            Look::Film => "Film",
        }
        .to_owned()
    };
    let mut look = settings.colour_look();
    let help = "Original has the yellow haze of the game, MW subtle a little of it, Untouched none. Natural, Modern and Film \
                are new colours for the picture without the haze.";
    if kit::pick_named(ui, "Colour look", &mut look, &Look::ALL, d.colour_look(), name, help) {
        settings.select_colour_look(look);
    }
    if let Some(mut strength) = settings.colour_strength() {
        let mut usual = *d;
        usual.select_colour_look(look);
        if kit::slider(ui, "Look strength", &mut strength, 0.0..=1.0, usual.colour_strength(), Fmt::NUMBER, "") {
            settings.set_colour_strength(strength);
        }
    }
    let nights = &mut settings.appearance.colour.brighter_nights;
    let usual = d.appearance.colour.brighter_nights;
    let help = "Lifts the dark parts of a night, with any look. The day stays as it is.";
    kit::toggle(ui, "Brighter nights", nights, usual, help);
}
