//! A rival beside a list (`MenuStyle::Tracks`, a card with a [`RivalSheet`]): the pages behind the Blacklist that are
//! about one rival. A dark sheet under a strip of barrier tape, the rival's picture at its right with the rank set huge
//! beside it, the name over the picture's foot, what the rival says, and at the bottom what they ask for, with a tick
//! for what the player has.

use blackbox_ui::Rect;

use super::blacklist::status_text;
use super::dialog::{tape, wrap};
use super::{Align, Parts, tracks};
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::shape::{Shape, ease_out};
use crate::ui::theme::custom::text::{Label, Sizing, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{RivalNeed, RivalSheet, RivalStatus};

/// The room inside the sheet, the tape's height, and the largest the picture gets.
const PAD: f32 = 16.0;
const TAPE: f32 = 7.0;
const PICTURE: f32 = 168.0;
/// The smallest the picture gets to leave room for the rival's words.
const PICTURE_LEAST: f32 = 116.0;
/// The name over the picture's foot, the line under it, and the room the two take below the picture.
const NAME_SIZE: f32 = 28.0;
const ALIAS_SIZE: f32 = 13.0;
const HEAD: f32 = 34.0;
/// The rival's words: their size (what `wrap` measures at) and pitch.
const WORDS_SIZE: f32 = 13.0;
const WORDS_PITCH: f32 = 17.0;
/// The table of what the rival asks for: its pitch, its text, where the first figure ends from the right, and its tick.
const PITCH: f32 = 21.0;
const CELL: f32 = 14.0;
const SECOND: f32 = 92.0;
const TICK: f32 = 14.0;
const TICK_ROOM: f32 = 21.0;
/// The names of the table's columns: how far over it they stand, and the room kept over them.
const COLUMNS_UP: f32 = 9.0;
const COLUMNS_ROOM: f32 = 12.0;

impl Parts<'_, '_> {
    pub(super) fn rival_sheet(&mut self, rival: &RivalSheet) {
        let frame = self.frame();
        let Some(sheet) = tracks::sheet(&frame) else { return };
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.pace().open - 0.05, 0.28);
        let sheet = Rect { x: sheet.x + 26.0 * s * (1.0 - come), ..sheet };
        let (ink, accent) = (self.colour(keys::INK, 1.0), self.colour(keys::ACCENT, come));
        self.shape(Shape::new().upright().down(sheet, fade(ink, 0.90 * come), fade(ink, 0.80 * come)));
        let pad = PAD * s;
        let top = sheet.min_y() + TAPE * s;
        let (left, right) = (sheet.min_x() + pad, sheet.max_x() - pad);
        let words = wrap(&rival.words, right - left, sizing);
        let words = words.into_iter().filter(|line| !line.is_empty()).collect::<Vec<_>>();
        let under = pad + needs_height(rival, sizing) + sizing.units(HEAD + words.len() as f32 * WORDS_PITCH);
        let largest = (PICTURE * s).min(sheet.w * 0.5).min(sheet.h * 0.52);
        let side = (sheet.max_y() - top - under).clamp((PICTURE_LEAST * s).min(largest), largest);
        let picture = Rect::new(sheet.max_x() - side / 2.0, top + side / 2.0, side, side);
        self.rival_picture(&rival.info, picture, come);
        self.shape(tape(Rect::new(sheet.x, sheet.min_y() + TAPE * s / 2.0, sheet.w, TAPE * s), accent, ink));
        let name_y = picture.max_y() - sizing.units(4.0);
        self.rank(rival.info.rank, (left, (top + name_y) / 2.0 - sizing.units(6.0)), come);

        let name = Label::display(rival.name.to_uppercase(), NAME_SIZE).fitted(right - left, sizing).opacity(come);
        self.text(name, (left, name_y), Align::Left);
        let alias_y = name_y + sizing.units(NAME_SIZE * 0.5 + ALIAS_SIZE * 0.55);
        let alias = Label::label(rival.info.alias.clone(), ALIAS_SIZE).colour(keys::TEXT_SECONDARY).opacity(come);
        self.text(alias, (left, alias_y), Align::Left);
        if rival.defeated {
            let done = status_text(RivalStatus::Complete);
            self.chip(done, (keys::SUCCESS, 0.92), keys::ON_ACCENT, (right, alias_y), come);
        }

        let floor = self.rival_needs(rival, (left, right, sheet.max_y() - pad), come);
        let from = picture.max_y() + sizing.units(HEAD);
        let pitch = sizing.units(WORDS_PITCH);
        let room = ((floor - from) / pitch).floor().max(0.0) as usize;
        for (i, line) in clipped(words, room).into_iter().enumerate() {
            let line = Label::label(line, WORDS_SIZE).colour(keys::TEXT).opacity(0.84 * come);
            self.text(line, (left, from + (i as f32 + 0.5) * pitch), Align::Left);
        }
    }

    /// What the rival asks for, from `bottom` upwards. Returns where the text above it has to end.
    fn rival_needs(&mut self, rival: &RivalSheet, (left, right, bottom): (f32, f32, f32), come: f32) -> f32 {
        if rival.needs.is_empty() {
            return bottom;
        }
        let (s, sizing) = (self.frame().scale(), self.frame().sizing());
        let pitch = sizing.units(PITCH);
        let top = bottom - pitch * rival.needs.len() as f32;
        let middle = right - sizing.units(SECOND);
        for (i, need) in rival.needs.iter().enumerate() {
            self.rival_need(need, (left, middle, right), top + (i as f32 + 0.5) * pitch, come);
        }
        let names = top - sizing.units(COLUMNS_UP);
        for (name, x) in rival.columns.iter().zip([middle, right]) {
            let name = Label::heading(name.trim_end_matches(':').to_uppercase(), size::HEADING);
            self.text(name.colour(keys::TEXT_SECONDARY).opacity(come), (x, names), Align::Right);
        }
        let line = self.colour(keys::TEXT, 0.16 * come);
        self.shape(Shape::new().upright().slab(Rect::new((left + right) / 2.0, top, right - left, s), line));
        names - sizing.units(COLUMNS_ROOM)
    }

    fn rival_need(&mut self, need: &RivalNeed, (left, middle, right): (f32, f32, f32), y: f32, come: f32) {
        let (s, sizing) = (self.frame().scale(), self.frame().sizing());
        let side = TICK * s;
        let at = Rect::new(left + side / 2.0, y, side, side);
        let (key, mark) = match need.met {
            true => (keys::SUCCESS, Shape::new().upright().texture(art::CHECK, at, self.colour(keys::SUCCESS, come))),
            false => {
                let dot = Rect { w: 4.0 * s, h: 4.0 * s, ..at };
                (keys::TEXT, Shape::new().upright().slab(dot, self.colour(keys::TEXT, 0.34 * come)))
            }
        };
        self.shape(mark);
        let have = Label::numeric(need.have.clone(), CELL).colour(key).opacity(come);
        let room = middle - left - TICK_ROOM * s - have.width(sizing) - 8.0 * s;
        let name = Label::label(need.name.trim_end_matches(':').to_owned(), CELL).fitted(room.max(0.0), sizing);
        self.text(name.colour(keys::TEXT).opacity(0.92 * come), (left + TICK_ROOM * s, y), Align::Left);
        self.text(have, (middle, y), Align::Right);
        let goal = Label::numeric(need.need.clone(), CELL).colour(keys::TEXT_SECONDARY).opacity(come);
        self.text(goal, (right, y), Align::Right);
    }
}

/// The room the table of what the rival asks for takes, with the names over it.
fn needs_height(rival: &RivalSheet, sizing: Sizing) -> f32 {
    match rival.needs.len() {
        0 => 0.0,
        rows => sizing.units(rows as f32 * PITCH + COLUMNS_UP + COLUMNS_ROOM),
    }
}

/// The first `room` of `lines`, the last one ending in an ellipsis when more would follow.
pub(super) fn clipped(mut lines: Vec<String>, room: usize) -> Vec<String> {
    if lines.len() <= room {
        return lines;
    }
    lines.truncate(room);
    if let Some(last) = lines.last_mut() {
        last.push('…');
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::super::layout::MenuFrame;
    use super::super::tests::{ASPECT, built, list, text_at, texts};
    use super::*;
    use crate::ui::theme::{
        CarFact, ElementId, MenuEntry, MenuList, MenuStyle, MenuValue, PartCard, PartRow, RivalInfo,
    };

    fn page(words: &str, defeated: bool) -> MenuList {
        let need =
            |name: &str, have: &str, met| RivalNeed { name: name.into(), have: have.into(), need: "5".into(), met };
        let rival = RivalSheet {
            name: "Sonny".into(),
            info: RivalInfo { rank: 15, portrait: 0x55, alias: "Sonny".into(), ..RivalInfo::default() },
            defeated,
            words: words.into(),
            columns: ["Current:".into(), "Target:".into()],
            needs: vec![need("Race wins:", "6", true), need("Milestones:", "2", false)],
        };
        let wallet = vec![CarFact { name: "Bounty:".into(), value: "20,000".into(), short: false }];
        let card = PartCard { rival: Some(Box::new(rival)), wallet, ..PartCard::default() };
        let value = MenuValue::Part(PartRow { card: Some(Box::new(card)), ..PartRow::default() });
        let entries = vec![MenuEntry { value, ..MenuEntry::plain("Race events", true) }];
        MenuList { title: "Blacklist 15".into(), entries, ..list(MenuStyle::Tracks, 0) }
    }

    #[test]
    fn a_rival_stands_beside_the_rows_with_what_they_ask_for() {
        let nodes = built(ElementId::TrackSelect, page("Bring it.", false));
        let drawn = texts(&nodes);
        for text in ["SONNY", "15", "Bring it.", "CURRENT", "TARGET", "Race wins", "6", "5", "BOUNTY", "20,000"] {
            assert!(drawn.contains(&text), "{text:?} in {drawn:?}");
        }
        assert!(!drawn.contains(&status_text(RivalStatus::Complete).to_uppercase().as_str()));
        let ticks = nodes.iter().filter(|n| matches!(n.kind, blackbox_ui::NodeKind::Image { texture: art::CHECK, .. }));
        assert_eq!(ticks.count(), 1, "only what the player has is ticked");
        let y = |text: &str| text_at(&nodes, text).world.w_axis.y;
        assert!(y("Bring it.") < y("CURRENT") && y("CURRENT") < y("Race wins"));
    }

    #[test]
    fn a_beaten_rival_says_so() {
        let nodes = built(ElementId::TrackSelect, page("", true));
        assert!(texts(&nodes).contains(&status_text(RivalStatus::Complete).to_uppercase().as_str()));
    }

    #[test]
    fn a_few_words_fit_whole_over_the_table() {
        let words = "You think you can take me on, do you. ".repeat(3);
        let nodes = built(ElementId::TrackSelect, page(&words, false));
        assert!(texts(&nodes).iter().any(|text| text.ends_with("do you.")));
        assert!(!texts(&nodes).iter().any(|text| text.ends_with('…')));
    }

    #[test]
    fn long_words_stop_above_the_table() {
        let words = "You think you can take me on, do you. ".repeat(40);
        let nodes = built(ElementId::TrackSelect, page(&words, false));
        let sheet = tracks::sheet(&MenuFrame::new(ASPECT, 1.0)).unwrap();
        let last = nodes.iter().find(|n| n.text.as_deref().is_some_and(|text| text.ends_with('…'))).expect("cut");
        assert!(last.world.w_axis.y < text_at(&nodes, "CURRENT").world.w_axis.y);
        assert!(last.world.w_axis.y > sheet.min_y());
    }
}
