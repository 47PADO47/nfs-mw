//! Tests for what the pages of parts, races and messages have besides their rows.

use super::super::layout::MenuFrame;
use super::super::tests::{ASPECT, built, list, text_at, texts};
use super::*;
use crate::ui::theme::{ElementId, MenuStyle};

fn part(label: &str, mark: PartMark, new: bool, card: Option<PartCard>) -> MenuEntry {
    let row = PartRow { part: true, mark, new, card: card.map(Box::new), ..PartRow::default() };
    MenuEntry { value: MenuValue::Part(row), ..MenuEntry::plain(label, true) }
}

#[test]
fn the_inbox_has_a_card_about_the_selected_message() {
    let card = PartCard { name: "A new rival".into(), lines: vec!["Mia".into()], ..PartCard::default() };
    let entries = vec![part("Hello", PartMark::None, true, Some(card)), part("Older", PartMark::None, false, None)];
    let nodes = built(ElementId::Sms, MenuList { entries, ..list(MenuStyle::Inbox, 0) });
    let drawn = texts(&nodes);
    for text in ["HELLO", "OLDER", "NEW", "A NEW RIVAL", "Mia"] {
        assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
    }
    assert!(text_at(&nodes, "Mia").world.w_axis.y > text_at(&nodes, "OLDER").world.w_axis.y);
}

#[test]
fn the_marks_take_their_room_from_the_name() {
    let sizing = MenuFrame::new(ASPECT, 1.0).sizing();
    let room = |mark, new| mark_room(&part("Street", mark, new, None), sizing, 1.0);
    assert_eq!(room(PartMark::None, false), 0.0);
    assert!(room(PartMark::Locked, true) > room(PartMark::Locked, false));
    assert_eq!(mark_room(&MenuEntry::plain("Career", true), sizing, 1.0), 0.0);
}
