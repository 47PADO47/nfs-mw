use super::super::tests::{choose, click, pass};
use super::*;
use crate::devtools::kit::driver;

fn open() -> (egui::Context, GraphicsLab, Settings) {
    let lab = GraphicsLab {
        open: true,
        profile_path: None,
        stats: ExperimentStats { supported: true, ..Default::default() },
        ..Default::default()
    };
    (egui::Context::default(), lab, crate::settings::look::standard())
}

#[test]
fn the_developer_pages_are_hidden_until_they_are_asked_for_and_the_search_finds_them() {
    let (ctx, mut lab, mut s) = open();
    pass(&ctx, &mut lab, &mut s, vec![]);
    let shapes = pass(&ctx, &mut lab, &mut s, vec![]);
    let texts = driver::texts(&shapes);
    assert!(texts.contains(&"Advanced") && !texts.contains(&"Diagnostics"), "{texts:?}");
    kit::search_for(&ctx, "parallax");
    let shapes = pass(&ctx, &mut lab, &mut s, vec![]);
    assert!(!driver::texts(&shapes).contains(&"Nothing matches."));
    kit::search_for(&ctx, "");
    lab.developer = true;
    pass(&ctx, &mut lab, &mut s, vec![]);
    let shapes = pass(&ctx, &mut lab, &mut s, vec![]);
    assert!(driver::texts(&shapes).contains(&"Diagnostics"));
}

#[test]
fn opening_the_simple_pages_changes_nothing_and_a_choice_reaches_the_renderer() {
    let (ctx, mut lab, mut s) = open();
    let before = s;
    pass(&ctx, &mut lab, &mut s, vec![]);
    click(&ctx, &mut lab, &mut s, "Advanced");
    pass(&ctx, &mut lab, &mut s, vec![]);
    assert_eq!(s, before);
    choose(&ctx, &mut lab, &mut s, "Lamp lighting", "Low");
    assert_eq!(s.level(Group::Lamps), Level::At(Quality::Low));
    assert_eq!(s.level(Group::Shadows), Level::At(Quality::VeryHigh));
}
