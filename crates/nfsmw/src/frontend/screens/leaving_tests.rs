use super::*;
use crate::ui::theme::custom::menu::SHADES;
use crate::ui::theme::{DEFAULT_ASPECT, MenuHint};

const FRAME: f32 = 1.0 / 60.0;

/// A page with its words and, when it stands on one, a shade.
fn page(slot: ElementId, title: &str, style: MenuStyle, shade: Option<u32>) -> Page {
    let node = |name_hash| UiNode { name_hash, world_colour: [255; 4], ..UiNode::default() };
    let nodes: Vec<UiNode> = shade.into_iter().map(node).chain([node(0)]).collect();
    let draw_order = (0..nodes.len()).collect();
    Page::new(slot, title.into(), style, Arc::new(UiTree { nodes, draw_order }))
}

/// A list with nothing on it.
fn bare() -> MenuList {
    MenuList {
        title: String::new(),
        message: String::new(),
        entries: Vec::new(),
        selected: 0,
        first: 0,
        hints: Vec::new(),
        style: MenuStyle::Sub,
        nudge: None,
        scroll: 0.0,
        aspect: DEFAULT_ASPECT,
    }
}

fn options(title: &str) -> Page {
    page(ElementId::OptionTable, title, MenuStyle::Sub, Some(SHADES[0]))
}

#[test]
fn a_page_that_closes_goes_out_and_is_then_gone() {
    let mut leaving = Leaving::default();
    assert!(leaving.follow(vec![options("Audio")], 1.0).is_empty());
    let first = leaving.follow(Vec::new(), 1.0 + FRAME);
    assert_eq!((first.len(), first[0].nodes[0].world_colour[3]), (1, 255), "whole on the first frame");
    assert_eq!(first[0].draw_order.len(), 2, "the last page takes the dark with it");
    let later = leaving.follow(Vec::new(), 1.0 + 5.0 * FRAME);
    assert!(later[0].nodes[0].world_colour[3] < 120 && later[0].nodes[1].world.w_axis.x < 0.0);
    assert!(leaving.follow(Vec::new(), 1.2).is_empty());
}

#[test]
fn the_next_page_keeps_the_dark_and_takes_the_place() {
    let mut leaving = Leaving::default();
    leaving.follow(vec![options("Audio")], 1.0);
    let gone = leaving.follow(vec![options("Video")], 1.0 + FRAME);
    assert_eq!(gone[0].draw_order, [1], "the words go, the shade is the new page's");
    let other = page(ElementId::Garage, "Garage", MenuStyle::Shop, Some(SHADES[1]));
    let gone = leaving.follow(vec![other], 1.0 + 2.0 * FRAME);
    assert_eq!(gone[0].draw_order.len(), 2, "another kind of dark comes: this one goes out");
}

#[test]
fn the_line_at_the_foot_changes_over_at_once_when_another_page_has_one() {
    let with_foot = |title: &str| {
        let world = glam::Mat4::from_translation(glam::Vec3::new(0.0, 206.0, 0.0));
        let nodes = vec![UiNode { world, world_colour: [255; 4], ..UiNode::default() }, UiNode::default()];
        let layer = Arc::new(UiTree { nodes, draw_order: vec![0, 1] });
        Page::new(ElementId::OptionTable, title.into(), MenuStyle::Sub, layer)
    };
    let mut leaving = Leaving::default();
    leaving.follow(vec![with_foot("Audio")], 1.0);
    assert_eq!(leaving.follow(vec![with_foot("Video")], 1.0 + FRAME)[0].draw_order, [1]);
    let mut closing = Leaving::default();
    closing.follow(vec![with_foot("Audio")], 1.0);
    assert_eq!(closing.follow(Vec::new(), 1.0 + FRAME)[0].draw_order, [0, 1], "the last page takes it along");
}

#[test]
fn a_page_under_a_question_stays_and_a_page_that_is_back_does_not_leave() {
    let mut leaving = Leaving::default();
    let question = || page(ElementId::Dialog, "Quit?", MenuStyle::Dialog, Some(SHADES[3]));
    leaving.follow(vec![options("Audio")], 1.0);
    assert!(leaving.follow(vec![question(), options("Audio")], 1.0 + FRAME).is_empty());
    assert_eq!(leaving.follow(vec![options("Audio")], 1.0 + 2.0 * FRAME).len(), 1, "only the question goes");
    assert!(leaving.follow(vec![question(), options("Audio")], 1.0 + 3.0 * FRAME).is_empty());
}

#[test]
fn pages_that_end_by_themselves_are_not_seen_off() {
    for style in [MenuStyle::Loading, MenuStyle::Photo, MenuStyle::Story, MenuStyle::Splash, MenuStyle::Credits] {
        let mut leaving = Leaving::default();
        leaving.follow(vec![page(ElementId::Loading, "", style, None)], 1.0);
        assert!(leaving.follow(Vec::new(), 1.0 + FRAME).is_empty(), "{style:?}");
    }
}

#[test]
fn the_menus_clock_waits_for_a_frame_that_loads() {
    let mut clock = MenuClock::default();
    clock.tick(FRAME);
    assert!((clock.tick(0.45) - FRAME - LONGEST_STEP).abs() < 1e-6);
}

#[test]
fn only_the_topmost_page_with_hints_has_them_at_the_foot() {
    let hint = |place| MenuHint { keys: Vec::new(), label: "Back".into(), action: None, place };
    let page = || MenuList { hints: vec![hint(HintPlace::Foot), hint(HintPlace::Tab { open: true })], ..bare() };
    let (mut bare_top, mut question, mut under) = (bare(), page(), page());
    let mut taken = false;
    for list in [&mut bare_top, &mut question, &mut under] {
        one_foot(list, &mut taken);
    }
    assert_eq!(question.hints.len(), 2, "a page without hints over it takes nothing");
    assert_eq!(under.hints.len(), 1, "the tabs stay");
    assert_eq!(under.hints[0].place, HintPlace::Tab { open: true });
}
