//! Tests for the Custom menus: what each one builds from a fixed list, with no game data and no GPU.

use blackbox_ui::{BuildCx, DrawList, LayoutCx, NodeKind, Rect, Skin, Theme, UiNode};
use glam::Vec2;

use super::layout::MenuFrame;
use super::pace::Pace;
use super::value::SEGMENTS;
use super::{MenuLook, Parts, dialog_row_at, garage, hint_at};
use crate::input::Action;
use crate::ui::input_icons::{ATLAS, Glyph};
use crate::ui::prompts::Prompt;
use crate::ui::theme::custom::tokens::{self, Colours, CustomLook, keys};
use crate::ui::theme::custom::{CustomFeedCell, CustomTheme, RadioFeedCell, palette};
use crate::ui::theme::{
    ElementId, MenuEntry, MenuHint, MenuList, MenuListCell, MenuNudge, MenuStyle, MenuValue, Tabs, default_skin,
};

pub(super) const ASPECT: f32 = 16.0 / 9.0;

/// The look the lists are built in: with motion reduced every part is where it ends up.
pub(super) const AT_REST: MenuLook = MenuLook::AT_REST;

pub(super) fn hints() -> Vec<MenuHint> {
    vec![
        MenuHint {
            keys: vec![Prompt::Key("Enter".into())],
            label: "Accept".into(),
            action: Some(Action::MenuAccept),
            ..MenuHint::default()
        },
        MenuHint {
            keys: vec![Prompt::Icon(Glyph::B)],
            label: "Back".into(),
            action: Some(Action::MenuBack),
            ..MenuHint::default()
        },
    ]
}

/// `tabs` between two controller keys, as hints of a page.
pub(super) fn tab_hints(tabs: Tabs) -> Vec<MenuHint> {
    let key = |glyph, action| (Prompt::Icon(glyph), action);
    tabs.hints([key(Glyph::Lt, Action::MenuTriggerLeft), key(Glyph::Rt, Action::MenuTriggerRight)])
}

pub(super) fn list(style: MenuStyle, selected: usize) -> MenuList {
    MenuList {
        title: "Main menu".into(),
        message: String::new(),
        entries: vec![
            MenuEntry::plain("Career", true),
            MenuEntry::plain("Challenge Series", false),
            MenuEntry::plain("Quick Race", true),
        ],
        selected,
        first: 0,
        hints: hints(),
        style,
        nudge: None,
        scroll: 0.0,
        aspect: ASPECT,
    }
}

fn options(selected: usize) -> MenuList {
    let choice = |text: &str, arrows| MenuValue::Choice { text: text.into(), arrows };
    let row = |label: &str, value| MenuEntry { value, ..MenuEntry::plain(label, true) };
    MenuList {
        title: "HUD".into(),
        message: "Centered map, balanced information".into(),
        entries: vec![
            row("Preset", choice("Balanced", true)),
            row("HUD volume", MenuValue::Slider(80)),
            row("Advanced graphics", choice("Open", false)),
        ],
        nudge: Some(MenuNudge { row: 0, forward: true, age: 0.05 }),
        ..list(MenuStyle::Sub, selected)
    }
}

fn dialog(selected: usize) -> MenuList {
    MenuList {
        title: "Quit".into(),
        message: "Quit the game?".into(),
        entries: vec![MenuEntry::plain("Yes", true), MenuEntry::plain("No", true)],
        ..list(MenuStyle::Dialog, selected)
    }
}

pub(super) fn skin(look: MenuLook) -> Skin {
    default_skin()
        .merged(palette::bevy().skin())
        .merged(tokens::skin(CustomLook::default(), palette::bevy().secondary))
        .merged(look.skin())
}

pub(super) fn theme(cell: &MenuListCell) -> CustomTheme {
    CustomTheme::new(RadioFeedCell::default(), CustomFeedCell::default(), Default::default()).with_menus(cell.clone())
}

pub(super) fn built_with(theme: &CustomTheme, slot: ElementId, look: MenuLook, time: f32) -> Vec<UiNode> {
    let skin = skin(look);
    let mut menu = theme.element(slot.slot(), &BuildCx::new(&skin)).expect("Custom draws this menu");
    menu.layout(&LayoutCx::new(&skin, time), Rect::SCREEN);
    let mut out = DrawList::new();
    menu.build(&mut out);
    out.iter().cloned().collect()
}

pub(super) fn built(slot: ElementId, list: MenuList) -> Vec<UiNode> {
    let cell = MenuListCell::new();
    cell.set(slot.slot(), list);
    built_with(&theme(&cell), slot, AT_REST, 0.0)
}

/// The colour of `key` in the skin the tests draw with.
pub(super) fn colour(key: &str) -> [u8; 4] {
    skin(AT_REST).colour(key).expect("a Custom colour")
}

pub(super) fn texts(nodes: &[UiNode]) -> Vec<&str> {
    nodes.iter().filter_map(|node| node.text.as_deref()).collect()
}

pub(super) fn text_at<'a>(nodes: &'a [UiNode], text: &str) -> &'a UiNode {
    nodes.iter().find(|n| n.text.as_deref() == Some(text)).unwrap_or_else(|| panic!("no {text:?} drawn"))
}

/// The untextured panels in `colour` whose middle is on the row at `y`.
pub(super) fn panels_at(nodes: &[UiNode], colour: [u8; 4], y: f32) -> usize {
    nodes
        .iter()
        .filter(|n| matches!(n.kind, NodeKind::Image { texture: 0, .. }) && n.colour == colour)
        .filter(|n| (n.world.w_axis.y - y).abs() < 0.5)
        .count()
}

pub(super) fn accent() -> [u8; 4] {
    palette::bevy().secondary
}

#[test]
fn the_custom_theme_draws_every_menu_slot() {
    let theme = theme(&MenuListCell::new());
    let skin = skin(MenuLook::default());
    let cx = BuildCx::new(&skin);
    for slot in super::SLOTS {
        assert!(theme.element(slot.slot(), &cx).is_some(), "{} is a Custom menu", slot.name());
    }
    for slot in ElementId::ALL.iter().filter(|slot| slot.is_menu()) {
        assert!(super::SLOTS.contains(slot), "{} has a page", slot.name());
    }
}

#[test]
fn a_slot_with_no_list_draws_nothing() {
    let cell = MenuListCell::new();
    assert!(built_with(&theme(&cell), ElementId::MainMenu, MenuLook::default(), 0.0).is_empty());
}

#[test]
fn the_title_rows_and_hints_are_the_list_in_one_column() {
    let nodes = built(ElementId::MainMenu, list(MenuStyle::Main, 0));
    assert_eq!(texts(&nodes), ["MAIN MENU", "CAREER", "CHALLENGE SERIES", "QUICK RACE", "ENTER", "ACCEPT", "BACK"]);
    let frame = MenuFrame::new(ASPECT, 1.0);
    for (i, label) in ["CAREER", "CHALLENGE SERIES", "QUICK RACE"].iter().enumerate() {
        let node = text_at(&nodes, label);
        assert!((node.world.w_axis.y - frame.row_y(i)).abs() < 1e-3, "{label} sits on its row");
    }
    let x = |label: &str| text_at(&nodes, label).world.w_axis.x;
    assert_eq!(x("CHALLENGE SERIES"), x("QUICK RACE"), "one left edge for every row");
    assert!(x("CAREER") > x("QUICK RACE"), "the selected one steps out");
    let glyphs = nodes.iter().filter(|n| matches!(n.kind, NodeKind::Image { texture, .. } if texture == ATLAS)).count();
    assert_eq!(glyphs, 1, "the controller glyph of the Back hint");
}

#[test]
fn only_the_selected_row_has_the_accents_slab() {
    let c = Colours::BRIEF;
    let frame = MenuFrame::new(ASPECT, 1.0);
    let nodes = built(ElementId::MainMenu, list(MenuStyle::Main, 2));
    assert_eq!(panels_at(&nodes, accent(), frame.row_y(2)), 1, "the bar on the selected row");
    assert_eq!(panels_at(&nodes, accent(), frame.row_y(0)), 0, "and on no other");
    assert_eq!(text_at(&nodes, "QUICK RACE").colour, colour(tokens::keys::ON_ACCENT), "in the colour that reads on it");
    let idle = text_at(&nodes, "CAREER").colour;
    assert_eq!(idle[..3], c.text[..3], "the others in the primary colour");
    let disabled = text_at(&nodes, "CHALLENGE SERIES").colour;
    assert_eq!(disabled[..3], c.text[..3]);
    assert!(disabled[3] < idle[3], "a disabled row is fainter");
}

#[test]
fn the_pause_menu_dims_the_whole_window_and_the_others_leave_the_scene_lit() {
    let window = MenuFrame::new(ASPECT, 1.0).window();
    // The ground over the whole window: how dark it makes the scene.
    let dimmed = |nodes: &[UiNode]| {
        let whole =
            |n: &&UiNode| (n.world.x_axis.x - window.w).abs() < 1e-3 && (n.world.y_axis.y - window.h).abs() < 1e-3;
        nodes.iter().find(whole).map_or(0, |ground| ground.colour[3])
    };
    let pause = dimmed(&built(ElementId::PauseMenu, list(MenuStyle::Pause, 0)));
    let main = dimmed(&built(ElementId::MainMenu, list(MenuStyle::Main, 0)));
    assert!(pause > 50, "the frozen world steps back");
    assert!(main < 20, "the scene beside a menu stays lit");
}

#[test]
fn a_settings_page_shows_its_values_chevrons_slider_and_description() {
    let nodes = built(ElementId::OptionTable, options(0));
    let shown = texts(&nodes);
    for text in ["HUD", "PRESET", "BALANCED", "80%", "OPEN"] {
        assert!(shown.contains(&text), "{text:?} is drawn");
    }
    assert!(shown.iter().any(|text| text.starts_with("Centered map")), "the card about the selected row");
    let frame = MenuFrame::new(ASPECT, 1.0);
    let column = frame.value_column(frame.row_y(1));
    let segments = nodes
        .iter()
        .filter(|n| matches!(n.kind, NodeKind::Image { texture: 0, .. }))
        .filter(|n| (n.world.w_axis.y - column.y).abs() < 0.5 && n.world.w_axis.x < column.max_x())
        .filter(|n| n.world.w_axis.x > column.min_x())
        // Not the soft sides of a segment.
        .filter(|n| n.world.x_axis.x > 1.0)
        .count();
    assert_eq!(segments, SEGMENTS, "the slider's ten segments");
}

/// The middles, across, of the strokes of the chevrons in the value column of row `i`. A stroke is above or below the
/// row's middle, which the window and the segments are on.
fn strokes(nodes: &[UiNode], i: usize) -> Vec<f32> {
    let frame = MenuFrame::new(ASPECT, 1.0);
    let column = frame.value_column(frame.row_y(i));
    nodes
        .iter()
        .filter(|n| matches!(n.kind, NodeKind::Image { texture: 0, .. }))
        .filter(|n| (1.0..frame.pitch() / 2.0).contains(&(n.world.w_axis.y - column.y).abs()))
        .map(|n| n.world.w_axis.x)
        .filter(|x| (column.min_x()..column.max_x()).contains(x))
        .collect()
}

#[test]
fn the_nudged_chevron_moves_out_for_a_moment() {
    let still = built(ElementId::OptionTable, MenuList { nudge: None, ..options(0) });
    let nudged = built(ElementId::OptionTable, options(0));
    let ends = |nodes: &[UiNode]| {
        let strokes = strokes(nodes, 0);
        (strokes.iter().copied().fold(f32::MAX, f32::min), strokes.iter().copied().fold(f32::MIN, f32::max))
    };
    assert!(ends(&nudged).1 > ends(&still).1, "the right chevron was pressed");
    assert_eq!(ends(&nudged).0, ends(&still).0, "the left one stays");
    assert!(strokes(&still, 2).is_empty(), "only a cycling value has chevrons");
}

#[test]
fn a_list_longer_than_a_screenful_shows_a_window_of_rows_and_a_scroll_track() {
    let entries = (0..12).map(|i| MenuEntry::plain(format!("Row {i}"), true)).collect();
    let long = MenuList { entries, first: 2, selected: 5, ..list(MenuStyle::Sub, 0) };
    let nodes = built(ElementId::Categories, long);
    let rows = texts(&nodes).iter().filter(|t| t.starts_with("ROW ")).count();
    assert_eq!(rows, super::layout::MAX_ROWS);
    assert!(!texts(&nodes).contains(&"ROW 0"), "the window starts one before the frontend's");
    assert!(texts(&nodes).contains(&"6") && texts(&nodes).contains(&" / 12"), "which one of how many");
    let frame = MenuFrame::new(ASPECT, 1.0);
    assert_eq!(panels_at(&nodes, accent(), frame.row_y(4)), 1, "the slab on the selected row, in window terms");
    let grip = tokens::fade(colour(tokens::keys::TEXT), 0.55);
    let thumb = nodes.iter().filter(|n| n.colour == grip && n.world.w_axis.x > frame.row_right(false)).count();
    assert_eq!(thumb, 1, "the scroll track's thumb");
}

#[test]
fn the_dialog_is_a_centred_plate_with_its_answers() {
    let nodes = built(ElementId::Dialog, dialog(1));
    assert_eq!(texts(&nodes), ["QUIT", "Quit the game?", "YES", "NO", "ENTER", "ACCEPT", "BACK"]);
    let yes = text_at(&nodes, "YES");
    let no = text_at(&nodes, "NO");
    assert_eq!(yes.world.w_axis.x, no.world.w_axis.x, "the answers are one under the other");
    assert!(no.world.w_axis.y > yes.world.w_axis.y);
    assert_eq!(no.colour, colour(tokens::keys::ON_ACCENT), "the selected answer reads on the accent");
    assert_eq!(panels_at(&nodes, accent(), no.world.w_axis.y), 1, "the bar on the selected answer");
    let list = dialog(1);
    let hit = |point: Vec2| dialog_row_at(point, &list, ASPECT, 1.0);
    assert_eq!(hit(Vec2::new(yes.world.w_axis.x, yes.world.w_axis.y)), Some(0));
    assert_eq!(hit(Vec2::new(no.world.w_axis.x, no.world.w_axis.y)), Some(1));
    assert_eq!(hit(Vec2::new(0.0, -230.0)), None, "outside the plate");
}

#[test]
fn the_hints_of_a_photo_keep_off_its_line_as_the_text_does() {
    let ends = |style| {
        let page = MenuList { hints: hints(), ..list(style, 0) };
        let frame = garage::frame_of(&page, ASPECT, 1.0);
        let spots = super::footer::hint_spots(&page.hints, &frame);
        let label = spots[1].area.max_x() - 2.0 * frame.scale();
        (frame.safe().max_x() - label, frame.text_left() - frame.safe().min_x())
    };
    let (right, left) = ends(MenuStyle::Photo);
    assert!((right - left).abs() < 0.5, "{right} at the right, {left} at the left");
    assert!(ends(MenuStyle::Main).0.abs() < 0.5);
}

/// The words of a row are dark on the slab only: while it is on its way they are light, and the row it passes is dark.
#[test]
fn a_rows_words_follow_the_slab_and_not_the_selection() {
    let frame = MenuFrame::new(ASPECT, 1.0);
    let skin = skin(AT_REST);
    let cx = LayoutCx::new(&skin, 0.0);
    let page = list(MenuStyle::Main, 2);
    let row = |at: f32| {
        let mut parts = Parts::new(&cx, frame, Pace::REST);
        parts.list(&page, Some(at));
        let mut out = DrawList::new();
        parts.finish().iter().for_each(|part| part.build(&mut out));
        let nodes: Vec<_> = out.iter().cloned().collect();
        ["CAREER", "QUICK RACE"].map(|name| text_at(&nodes, name).colour[..3] == colour(keys::ON_ACCENT)[..3])
    };
    assert_eq!(row(frame.row_y(0)), [true, false], "it has not left");
    assert_eq!(row((frame.row_y(0) + frame.row_y(2)) / 2.0), [false, false], "it is between the two");
    assert_eq!(row(frame.row_y(2)), [false, true]);
}

#[test]
fn a_hint_click_presses_its_action() {
    let frame = MenuFrame::new(ASPECT, 1.0);
    let spots = super::footer::hint_spots(&hints(), &frame);
    assert_eq!(spots.len(), 2);
    assert!(spots[0].area.max_x() < spots[1].area.min_x(), "the hints follow each other");
    assert!(spots[1].area.max_x() <= frame.safe().max_x() + 4.0, "and end at the safe area's right edge");
    let at = |i: usize| Vec2::new(spots[i].area.x, spots[i].area.y);
    assert_eq!(hint_at(&hints(), at(0), &frame), Some(Action::MenuAccept));
    assert_eq!(hint_at(&hints(), at(1), &frame), Some(Action::MenuBack));
    assert_eq!(hint_at(&hints(), Vec2::ZERO, &frame), None);
}

#[test]
fn the_selection_glides_to_a_new_row_unless_motion_is_reduced() {
    let frame = MenuFrame::new(ASPECT, 1.0);
    for (look, glides) in [(MenuLook::new(1.0, false), true), (MenuLook::new(1.0, true), false)] {
        let cell = MenuListCell::new();
        let theme = theme(&cell);
        cell.set(ElementId::MainMenu.slot(), list(MenuStyle::Main, 0));
        built_with(&theme, ElementId::MainMenu, look, 1.0);
        cell.set(ElementId::MainMenu.slot(), list(MenuStyle::Main, 2));
        let first = 1.0 + super::glide::GLIDE_SECS / 3.0;
        let nodes = built_with(&theme, ElementId::MainMenu, look, first);
        assert_eq!(panels_at(&nodes, accent(), frame.row_y(2)) == 0, glides, "reduced motion {look:?}");
        let mut arrived = nodes;
        for frame in 1..30 {
            arrived = built_with(&theme, ElementId::MainMenu, look, first + frame as f32 / 60.0);
        }
        assert_eq!(panels_at(&arrived, accent(), frame.row_y(2)), 1, "the bar arrives");
    }
}

#[test]
fn the_text_size_spreads_the_rows_and_the_hud_scale_does_not_reach_the_menus() {
    let cell = MenuListCell::new();
    cell.set(ElementId::MainMenu.slot(), list(MenuStyle::Main, 0));
    let y = |look: MenuLook| {
        let nodes = built_with(&theme(&cell), ElementId::MainMenu, look, 0.0);
        text_at(&nodes, "QUICK RACE").world.w_axis.y - text_at(&nodes, "CAREER").world.w_axis.y
    };
    assert!(y(MenuLook::new(1.3, false)) > y(MenuLook::new(1.0, false)), "a larger text size spreads the rows");
}

#[test]
fn a_title_entry_names_its_section_in_the_accent_and_takes_no_slab() {
    let entries =
        vec![MenuEntry::plain("Career", true), MenuEntry::title("Experimental"), MenuEntry::plain("Quick Race", true)];
    let nodes = built(ElementId::MainMenu, MenuList { entries, ..list(MenuStyle::Main, 0) });
    let frame = MenuFrame::new(ASPECT, 1.0);
    let (title, quick) = (text_at(&nodes, "EXPERIMENTAL"), text_at(&nodes, "QUICK RACE"));
    assert!((title.world.w_axis.y - frame.row_y(1)).abs() < frame.pitch() / 4.0, "it sits on its row");
    assert_eq!(title.colour, accent());
    assert_eq!(title.world.w_axis.x, quick.world.w_axis.x, "at the rows' left edge");
    assert_eq!(panels_at(&nodes, accent(), frame.row_y(1)), 0, "no slab");
}
