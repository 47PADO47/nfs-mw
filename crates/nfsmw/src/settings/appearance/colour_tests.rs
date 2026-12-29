use super::*;
use crate::settings::appearance::Appearance;
use crate::settings::post::post_effects;
use crate::settings::{Partial, VisualStyle};
use blackbox_gfx::PostSettings;

fn settings(treatment: VisualTreatment, strength: Option<f32>) -> Settings {
    let mut settings = Settings::from(Partial::default());
    settings.visual_treatment = treatment;
    settings.appearance.treatment_strength = strength;
    settings
}

#[test]
fn every_older_choice_is_a_look_with_the_picture_it_had() {
    use VisualTreatment::{High, Low, Off, Reference};
    for (treatment, saved, look, strength) in [
        (Off, None, Look::Untouched, None),
        (Low, None, Look::Original, Some(0.5)),
        (High, None, Look::Original, Some(1.0)),
        (High, Some(0.2), Look::Original, Some(0.2)),
        (Reference, None, Look::Subtle, Some(1.0)),
        (Reference, Some(0.34), Look::Subtle, Some(0.34)),
    ] {
        let settings = settings(treatment, saved);
        assert_eq!((settings.colour_look(), settings.colour_strength()), (look, strength), "{treatment}");
        let post = post_effects(&settings);
        assert_eq!(post.colour_treatment, saved.unwrap_or_else(|| treatment.strength()), "{treatment}");
        assert_eq!(post.colour_treatment_override, treatment.parameter_override(), "{treatment}");
        assert_eq!(post.picture, PictureGrade::default(), "{treatment}");
    }
}

#[test]
fn the_roll_off_is_a_switch_that_starts_on_for_the_two_treatments() {
    use VisualTreatment::{High, Low, Off, Reference};
    for (treatment, saved, on) in [
        (High, None, true),
        (High, Some(0.95), true),
        (Low, None, true),
        (Reference, Some(0.34), true),
        (High, Some(0.0), false),
        (Off, None, false),
    ] {
        let mut settings = settings(treatment, saved);
        assert_eq!(post_effects(&settings).treatment_roll_off, on, "{treatment} {saved:?}");
        settings.appearance.colour.highlight_roll_off = false;
        assert!(!post_effects(&settings).treatment_roll_off, "{treatment} {saved:?} off");
    }
    let mut original = settings(High, None);
    original.select_visual_style(VisualStyle::OriginalPc);
    assert!(!post_effects(&original).treatment_roll_off, "the Original PC style is the original");
}

#[test]
fn an_older_profile_gets_the_roll_off() {
    let older: Colour = toml::from_str("subtle = 0.4").unwrap();
    assert!(older.highlight_roll_off);
}

#[test]
fn going_through_the_list_brings_back_the_same_picture() {
    for (treatment, strength) in [(VisualTreatment::Reference, 0.42), (VisualTreatment::High, 0.7)] {
        let mut settings = settings(treatment, Some(strength));
        let (look, before) = (settings.colour_look(), post_effects(&settings));
        for other in Look::ALL {
            settings.select_colour_look(other);
            assert_eq!(settings.colour_look(), other);
        }
        settings.select_colour_look(look);
        assert_eq!(post_effects(&settings), before, "{treatment}");
    }
}

#[test]
fn a_modern_look_starts_from_the_untreated_picture_and_has_one_curve() {
    for (look, drawn) in
        [(Look::Natural, PictureLook::Natural), (Look::Modern, PictureLook::Modern), (Look::Film, PictureLook::Film)]
    {
        let mut settings = settings(VisualTreatment::Reference, Some(0.34));
        settings.select_colour_look(look);
        settings.set_colour_strength(0.6);
        let post = post_effects(&settings);
        assert_eq!(post.colour_treatment, 0.0, "{look}");
        assert_eq!((post.picture.look, post.picture.strength), (drawn, 0.6), "{look}");
        // An older build reads only these.
        assert_eq!(settings.visual_treatment, VisualTreatment::Reference);
        assert_eq!(settings.appearance.treatment_strength, Some(0.34));
    }
}

#[test]
fn brighter_nights_go_with_every_look() {
    for look in Look::ALL {
        let mut settings = settings(VisualTreatment::High, None);
        settings.select_colour_look(look);
        let before = post_effects(&settings);
        settings.appearance.colour.brighter_nights = true;
        let after = post_effects(&settings);
        assert!(after.picture.brighter_nights, "{look}");
        let picture = PictureGrade { brighter_nights: false, ..after.picture };
        assert_eq!(PostSettings { picture, ..after }, before, "{look}");
    }
}

#[test]
fn the_choice_is_saved_and_a_profile_without_one_has_none() {
    let mut settings = settings(VisualTreatment::Off, None);
    settings.select_colour_look(Look::Film);
    settings.appearance.colour.film = 7.0;
    settings.appearance.colour.modern = f32::NAN;
    settings.appearance.colour.brighter_nights = true;
    let loaded = Appearance::read(&settings.appearance.value().unwrap(), "look round trip").unwrap();
    assert_eq!(loaded.colour, Colour { modern_look: NewLook::Film, brighter_nights: true, ..Default::default() });
    let old = Appearance::read(&toml::from_str("version=1").unwrap(), "older profile").unwrap();
    assert_eq!(old.colour, Colour::default());
}

#[test]
fn the_original_pc_style_puts_the_original_look_on() {
    let mut settings = settings(VisualTreatment::Off, None);
    settings.select_colour_look(Look::Modern);
    settings.select_visual_style(VisualStyle::OriginalPc);
    assert_eq!((settings.colour_look(), settings.colour_strength()), (Look::Original, Some(1.0)));
}
