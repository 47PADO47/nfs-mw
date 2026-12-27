//! What the page about one rival shows, and when the introduction of a new one shows it.

use blackbox_ui::{NodeKind, UiNode};

use super::super::layout::MenuFrame;
use super::super::tests::{ASPECT, AT_REST, built, built_with, list, text_at, texts, theme};
use crate::ui::theme::custom::menu::MenuLook;
use crate::ui::theme::rival_intro::{FACTS, LIST, LIST_GOES, LIT, NAME, NEXT, NEXT_GOES, TAG, TITLE, TOLD};
use crate::ui::theme::{ElementId, MenuEntry, MenuList, MenuListCell, MenuStyle, MenuValue, RivalInfo, RivalStatus};

const SCENE: u32 = 4001;
const TAG_KEY: u32 = 4002;
const PORTRAIT: u32 = 4003;

fn page(introduced: Option<f32>) -> MenuList {
    let info = RivalInfo {
        rank: 10,
        portrait: PORTRAIT,
        alias: "Baron".into(),
        car: "Porsche".into(),
        strength: "Infractions".into(),
        status: RivalStatus::InProgress,
        scene: SCENE,
        tag: TAG_KEY,
        introduced,
        ..RivalInfo::default()
    };
    let bio = "He is a rich guy from the coast and he thinks garage custom is an excuse for being broke. ";
    MenuList {
        title: "Blacklist 10".into(),
        message: bio.repeat(3),
        entries: vec![MenuEntry { value: MenuValue::Rival(info), ..MenuEntry::plain("Karl Smit", true) }],
        ..list(MenuStyle::Rival, 0)
    }
}

fn drawn_as(list: MenuList, look: MenuLook) -> Vec<UiNode> {
    let cell = MenuListCell::new();
    cell.set(ElementId::Blacklist.slot(), list);
    built_with(&theme(&cell), ElementId::Blacklist, look, 0.0)
}

fn at(age: f32) -> Vec<UiNode> {
    drawn_as(page(Some(age)), MenuLook::new(1.0, false))
}

fn pictures(nodes: &[UiNode], key: u32) -> Vec<&UiNode> {
    nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == key)).collect()
}

#[test]
fn the_page_has_the_rival_over_the_window_and_the_words_beside_them() {
    for (aspect, text_size) in [(ASPECT, 1.0), (4.0 / 3.0, 1.0), (21.0 / 9.0, 1.0), (ASPECT, 1.5)] {
        let look = MenuLook::new(text_size, true);
        let nodes = drawn_as(MenuList { aspect, ..page(None) }, look);
        let frame = MenuFrame::new(aspect, text_size);
        let window = frame.window();
        let scene = pictures(&nodes, SCENE)[0];
        assert!(scene.size.x >= window.w - 0.01 && scene.size.y >= window.h - 0.01, "{aspect}");
        assert_eq!((pictures(&nodes, TAG_KEY).len(), pictures(&nodes, PORTRAIT).len()), (1, 0));
        let drawn = texts(&nodes);
        for text in ["BLACKLIST 10", "KARL SMIT", "BARON", "CAR", "STRENGTH", "Porsche", "Infractions"] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        assert!(!drawn.contains(&"10"), "the rank is in the title only");
        let lines: Vec<&UiNode> =
            nodes.iter().filter(|n| n.text.as_ref().is_some_and(|t| t.contains("garage"))).collect();
        assert!(!lines.is_empty(), "the bio is there: {drawn:?}");
        let y = |text: &str| text_at(&nodes, text).world.w_axis.y;
        assert!(y("BLACKLIST 10") < y("KARL SMIT") && y("KARL SMIT") < y("BARON") && y("BARON") < y("CAR"));
        assert!(y("Porsche") < lines[0].world.w_axis.y);
        assert!(lines.iter().all(|line| line.world.w_axis.y < frame.footer_y()), "{aspect} {text_size}");
    }
}

#[test]
fn a_rival_with_no_picture_for_the_window_has_the_cut_out() {
    let mut bare = page(None);
    if let MenuValue::Rival(info) = &mut bare.entries[0].value {
        (info.scene, info.tag) = (0, 0);
    }
    let nodes = built(ElementId::Blacklist, bare);
    assert_eq!((pictures(&nodes, PORTRAIT).len(), pictures(&nodes, SCENE).len()), (1, 0));
}

#[test]
fn each_part_of_an_introduction_comes_on_its_sound() {
    let shown = |age: f32| -> Vec<bool> {
        let nodes = at(age);
        let has = |text: &str| texts(&nodes).contains(&text);
        vec![
            has("NEXT RIVAL"),
            has("BLACKLIST 10"),
            has("KARL SMIT"),
            !pictures(&nodes, TAG_KEY).is_empty(),
            has("CAR"),
            texts(&nodes).iter().any(|line| line.contains("garage")),
        ]
    };
    let step = 0.05;
    let [t, f] = [true, false];
    assert_eq!(shown(NEXT - step), [f, f, f, f, f, f]);
    assert_eq!(shown(NEXT + step), [t, f, f, f, f, f]);
    assert_eq!(shown(LIST + step), [t, t, f, f, f, f]);
    assert_eq!(shown(NEXT_GOES - step), [t, t, f, f, f, f]);
    assert_eq!(shown(LIST_GOES + 0.2), [f, f, f, f, f, f]);
    assert_eq!(shown(TITLE + step), [f, t, f, f, f, f]);
    assert_eq!(shown(NAME + step), [f, t, t, f, f, f]);
    assert_eq!(shown(TAG + step), [f, t, t, t, f, f]);
    assert_eq!(shown(FACTS - step), [f, t, t, t, f, f]);
    assert_eq!(shown(FACTS + step), [f, t, t, t, t, f]);
    assert_eq!(shown(TOLD), [f, t, t, t, t, t]);
}

#[test]
fn the_introduction_ends_on_the_page_a_menu_opens() {
    let place = |nodes: &[UiNode], text: &str| text_at(nodes, text).world.w_axis;
    let (told, plain) = (at(TOLD + 1.0), drawn_as(page(None), AT_REST));
    for text in ["BLACKLIST 10", "KARL SMIT", "BARON", "Porsche"] {
        assert!(place(&told, text).distance(place(&plain, text)) < 0.5, "{text}");
    }
    assert!(place(&at(LIT + 1.5), "KARL SMIT").y > place(&told, "KARL SMIT").y + 20.0, "it makes room for the facts");
}

#[test]
fn without_motion_the_parts_keep_their_places() {
    let still = |age: f32| drawn_as(page(Some(age)), AT_REST);
    let place = |age: f32, text: &str| text_at(&still(age), text).world;
    assert_eq!(place(NEXT + 0.02, "NEXT RIVAL"), place(NEXT + 1.0, "NEXT RIVAL"));
    assert_eq!(place(NAME + 0.02, "KARL SMIT"), place(NAME + 1.0, "KARL SMIT"));
}

#[test]
fn the_page_is_dark_when_it_is_left() {
    let nodes = built(ElementId::Blacklist, MenuList { scroll: 1.0, ..page(None) });
    let last = nodes.last().expect("the page is drawn");
    assert_eq!(last.colour[3], 255);
}
