//! What each visual style stands for.
use super::*;

#[test]
fn varied_surfaces_and_new_sparks_belong_to_the_enhanced_style() {
    let look = |s: &Settings| (s.appearance.lighting.surface_variation, s.spark_style);
    let mut s = Settings::from(Partial::default());
    s.select_visual_style(VisualStyle::OriginalPc);
    assert_eq!(look(&s), (false, SparkStyle::OriginalPc));
    let text = crate::settings::write::merge("", &s.appearance_layer()).unwrap();
    let loaded = Settings::from(crate::settings::file::parse(&text, "saved"));
    assert_eq!(look(&loaded), (false, SparkStyle::OriginalPc));
    assert_eq!(loaded.visual_style(), VisualStyle::OriginalPc);
    s.select_visual_style(VisualStyle::Enhanced);
    assert_eq!(look(&s), (true, SparkStyle::Enhanced));

    // A profile without these keys gets what its style stands for; a saved choice stays.
    let read = |text: &str| look(&Settings::from(crate::settings::file::parse(text, "profile")));
    let original = "[appearance]\nversion=1\nstyle='original-pc'\n[appearance.lighting]\n";
    assert_eq!(read(original), (false, SparkStyle::OriginalPc));
    assert_eq!(read(&original.replace("original-pc", "enhanced")), (true, SparkStyle::Enhanced));
    let chosen = format!("spark_style='enhanced'\n{original}surface_variation=true\n");
    assert_eq!(read(&chosen), (true, SparkStyle::Enhanced));
}
