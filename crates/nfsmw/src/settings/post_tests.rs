use super::*;
use crate::cli::{Cli, Command};
use blackbox_gfx::{Antialiasing, PostSettings};
use clap::Parser;

fn view_layer(flags: &[&str]) -> Partial {
    let cli = Cli::try_parse_from(["nfsmw", "view-world"].into_iter().chain(flags.iter().copied())).unwrap();
    let Some(Command::ViewWorld { view, .. }) = cli.command else { unreachable!() };
    view.settings_layer()
}

#[test]
fn every_effect_is_off_by_default_except_the_dither() {
    let defaults = Settings::from(Partial::default());
    assert_eq!(defaults.post_aa, PostAa::Off);
    // Only the dither of the last step stays on; the original PC style rounds as the original did.
    assert_eq!(post_effects(&defaults), PostSettings { dither: true, ..PostSettings::default() });
    assert!(post_effects(&defaults).effects().is_empty());
    let mut original = defaults;
    original.appearance.style = crate::settings::VisualStyle::OriginalPc;
    assert_eq!(post_effects(&original), PostSettings::default());
}

#[test]
fn names_round_trip_and_anything_else_is_rejected() {
    for text in ["off", "fxaa", "smaa", "taa"] {
        assert_eq!(text.parse::<PostAa>().unwrap().to_string(), text);
    }
    for text in ["msaa", "FXAA", "TAA", "on", " taa"] {
        assert!(text.parse::<PostAa>().is_err(), "{text:?}");
    }
}

#[test]
fn bloom_needs_another_style_than_original_pc() {
    let mut s = Settings::from(Partial::default());
    s.appearance.optics.physical_bloom = 0.4;
    assert_eq!(post_effects(&s).physical_bloom, 0.4);
    s.appearance.style = crate::settings::VisualStyle::OriginalPc;
    assert_eq!(post_effects(&s).physical_bloom, 0.0);
}

#[test]
fn the_settings_map_to_the_renderer_effects() {
    let mut all = Settings::from(Partial { post_aa: Some(PostAa::Fxaa), ..Partial::default() });
    all.appearance.optics.physical_bloom = 0.4;
    let effects = post_effects(&all);
    assert_eq!(effects.antialiasing, Antialiasing::Fxaa);
    assert_eq!(effects.physical_bloom, 0.4);
    assert_eq!(effects.effects().len(), 2);
    let only_aa = Settings::from(Partial { post_aa: Some(PostAa::Fxaa), ..Partial::default() });
    assert_eq!(post_effects(&only_aa).effects(), [blackbox_gfx::PostEffect::Fxaa]);
}

#[test]
fn layers_resolve_in_order_independently_and_bad_values_fall_through() {
    let file = file::parse("post_aa = 'fxaa'", "test");
    let environment = env::read(|key| (key == env::POST_AA).then(|| "msaa".into()));
    let resolved = Settings::from(environment.or(file));
    assert_eq!(resolved.post_aa, PostAa::Fxaa, "a bad environment value falls through to the file");
    let cli = view_layer(&["--post-aa", "smaa"]);
    let resolved = Settings::from(cli.or(environment).or(file));
    assert_eq!(resolved.post_aa, PostAa::Smaa);
    assert_eq!(file::parse("post_aa = 'msaa'", "test"), Partial::default());
}

#[test]
fn a_file_from_before_the_tone_mapping_went_still_loads_and_its_choice_means_nothing() {
    for old in ["aces", "off"] {
        let file = file::parse(&format!("post_tonemap = '{old}'\npost_aa = 'fxaa'"), "test");
        assert_eq!(file, Partial { post_aa: Some(PostAa::Fxaa), ..Partial::default() }, "{old}");
        assert_eq!(post_effects(&Settings::from(file)).effects(), [blackbox_gfx::PostEffect::Fxaa], "{old}");
    }
}

#[test]
fn the_command_line_is_optional_and_strict() {
    assert_eq!(view_layer(&[]).post_aa, None);
    assert_eq!(view_layer(&["--post-aa", "fxaa"]).post_aa, Some(PostAa::Fxaa));
    assert_eq!(view_layer(&["--post-aa", "off"]).post_aa, Some(PostAa::Off));
    assert_eq!(view_layer(&["--post-aa", "taa"]).post_aa, Some(PostAa::Taa));
    assert_eq!(view_layer(&["--post-aa", "smaa"]).post_aa, Some(PostAa::Smaa));
    assert!(Cli::try_parse_from(["nfsmw", "view-world", "--post-aa", "msaa"]).is_err());
}

#[test]
fn choices_round_trip_through_the_config_file_without_dropping_other_keys() {
    let changes = Partial { post_aa: Some(PostAa::Fxaa), ..Partial::default() };
    let text = write::merge("future_option = 5\nsmoke_quality = 'high'", &changes).unwrap();
    assert_eq!(file::parse(&text, "test").smoke_quality, Some(SmokeQuality::High));
    let table = text.parse::<toml::Table>().unwrap();
    assert_eq!(table["future_option"].as_integer(), Some(5));
    assert_eq!(table["post_aa"].as_str(), Some("fxaa"));
    assert_eq!(file::parse(&write::merge("", &changes).unwrap(), "test"), changes);
}
