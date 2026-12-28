//! What the pages whose rows are parts, races or messages have besides them: the money at the top right, a mark at the end
//! of a row the car has, the cart holds or the career still locks, and in the inbox (`MenuStyle::Inbox`) a card about the
//! selected message at the lower right. The pages of the garage itself are drawn by `garage.rs`.

use blackbox_ui::{DEFAULT_Z, Rect};

use super::dialog::wrap;
use super::list::row_colour;
use super::{Align, Parts};
use crate::i18n::t;
use crate::ui::theme::custom::notify::icon::icon;
use crate::ui::theme::custom::shape::{Shape, ease_out};
use crate::ui::theme::custom::text::{Label, Sizing, size};
use crate::ui::theme::custom::tokens::keys;
use crate::ui::theme::{CarFact, MenuEntry, MenuList, MenuValue, PartCard, PartMark, PartRow};

/// A mark's side, its distance from the row's end, and the word before it.
const MARK: f32 = 14.0;
const MARK_IN: f32 = 19.0;
/// The least of its colour a mark keeps on a dimmed row: it tells why the row is dim.
const MARK_SEEN: f32 = 0.72;
const NEW_SIZE: f32 = 10.0;
const ROW_PRICE: f32 = 14.0;
/// The money: how far below the safe area's top its names stand, its values' drop and size, and the gap between two.
const WALLET_IN: f32 = 6.0;
const WALLET_DROP: f32 = 17.0;
const WALLET_SIZE: f32 = 20.0;
const WALLET_GAP: f32 = 24.0;
/// Where the money ends.
pub(super) const WALLET_BOTTOM: f32 = WALLET_IN + WALLET_DROP + 0.5 * WALLET_SIZE;
/// The card: its width, the room inside it, its height above the hints, and the pitch and size of its parts.
const WIDTH: f32 = 262.0;
/// How long new words on the card take to come in.
const CARD_COME: f32 = 0.20;
const PAD: f32 = 14.0;
const CARD_UP: f32 = 24.0;
const HEAD: f32 = 25.0;
const NAME_SIZE: f32 = 20.0;
const LINE_PITCH: f32 = 16.0;
const LINE_SIZE: f32 = 13.0;

/// What the page says about its selected row.
pub(super) fn card(list: &MenuList) -> Option<&PartCard> {
    match &list.entries.get(list.selected)?.value {
        MenuValue::Part(row) => row.card.as_deref(),
        _ => None,
    }
}

/// The ratings the bars go to.
pub(super) fn ratings(list: &MenuList) -> [f32; 3] {
    card(list).and_then(|card| card.ratings).unwrap_or_default().map(|rating| rating.clamp(0.0, 1.0))
}

/// How wide [`Parts::fact_column`] sets `fact` with its value `tall`.
pub(super) fn fact_width(fact: &CarFact, tall: f32, sizing: Sizing) -> f32 {
    let name = Label::heading(fact.name.trim_end_matches(':').to_uppercase(), size::HEADING);
    name.width(sizing).max(Label::numeric(fact.value.clone(), tall).width(sizing))
}

/// The room the end of a row keeps for its marks.
pub(super) fn mark_room(entry: &MenuEntry, sizing: Sizing, s: f32) -> f32 {
    let MenuValue::Part(row) = &entry.value else { return 0.0 };
    let mark = match row.mark {
        PartMark::None | PartMark::Turning => 0.0,
        _ => MARK_IN * s,
    };
    let new = match row.new {
        true => new_label().width(sizing) + 8.0 * s,
        false => 0.0,
    };
    let price = match row.price.is_empty() {
        true => 0.0,
        false => price_label(row).width(sizing) + 10.0 * s,
    };
    mark + new + price
}

fn price_label(row: &PartRow) -> Label {
    Label::numeric(row.price.clone(), ROW_PRICE)
}

fn new_label() -> Label {
    Label::heading(t!("garage-new").to_uppercase(), NEW_SIZE)
}

/// Whether the page sells: its rows then stand on slats, like the rows of a settings page.
pub(super) fn sells(list: &MenuList) -> bool {
    list.entries.iter().any(|entry| matches!(&entry.value, MenuValue::Part(row) if row.part))
}

/// The word and the pictogram of a mark.
pub(super) fn told(mark: PartMark) -> Option<(String, &'static str)> {
    match mark {
        PartMark::None | PartMark::Turning => None,
        PartMark::Installed => Some((t!("garage-installed"), "checkpoint")),
        PartMark::InCart => Some((t!("garage-in-cart"), "cart")),
        PartMark::Locked => Some((t!("garage-locked"), "locked")),
        PartMark::Won => Some((t!("menus-won"), "checkpoint")),
        PartMark::Done => Some((t!("career-sheet-complete"), "checkpoint")),
    }
}

impl Parts<'_, '_> {
    /// The mark at the end of the row at `y`, and the word on a new one.
    pub(super) fn part_mark(&mut self, entry: &MenuEntry, row: &PartRow, selected: bool, y: f32, come: f32) {
        let frame = self.frame();
        let s = frame.scale();
        let mut right = frame.row_right(false) - 10.0 * s;
        let (own, alpha) = row_colour(entry, selected);
        if let Some((_, pictogram)) = told(row.mark) {
            let side = MARK * s;
            let key = match (selected, row.mark) {
                (false, PartMark::Installed | PartMark::Won | PartMark::Done) => keys::SUCCESS,
                (false, PartMark::InCart) => keys::ACCENT,
                _ => own,
            };
            let colour = self.colour(key, alpha.max(MARK_SEEN) * come);
            self.add(icon(pictogram, Rect::new(right - side / 2.0, y, side, side), colour, DEFAULT_Z));
            right -= MARK_IN * s;
        }
        if !row.price.is_empty() {
            self.text(price_label(row).colour(own).opacity(alpha * come), (right, y), Align::Right);
        }
        if !row.new {
            return;
        }
        let key = match selected {
            true => own,
            false => keys::ACCENT,
        };
        self.text(new_label().colour(key).opacity(come), (right, y), Align::Right);
    }

    /// What the inbox has beside its rows: the card about the selected message.
    pub(super) fn message_card(&mut self, list: &MenuList) {
        let Some(card) = card(list).filter(|card| !card.name.is_empty()) else { return };
        self.part_card(card);
    }

    /// The money at the top right, the last fact at the edge.
    pub(super) fn wallet(&mut self, facts: &[CarFact]) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.pace().open - 0.04, 0.18);
        let y = frame.safe().min_y() + sizing.units(WALLET_IN);
        let mut right = frame.safe().max_x();
        for fact in facts.iter().rev() {
            right -= self.fact_column(fact, (right, y), (WALLET_DROP, WALLET_SIZE), come) + WALLET_GAP * s;
        }
    }

    /// A fact as two lines that end at `right`: its name, and its value `drop` below it. Returns how wide it is.
    pub(super) fn fact_column(
        &mut self,
        fact: &CarFact,
        (right, y): (f32, f32),
        (drop, tall): (f32, f32),
        come: f32,
    ) -> f32 {
        let sizing = self.frame().sizing();
        let key = match fact.short {
            true => keys::DANGER,
            false => keys::TEXT,
        };
        let name = Label::heading(fact.name.trim_end_matches(':').to_uppercase(), size::HEADING).opacity(come);
        let value = Label::numeric(fact.value.clone(), tall).colour(key).opacity(come);
        let width = name.width(sizing).max(value.width(sizing));
        self.lettered(name, (right, y), Align::Right);
        self.lettered(value, (right, y + sizing.units(drop)), Align::Right);
        width
    }

    /// The card: its name and what is known of it. It stands on the hints and grows upwards.
    fn part_card(&mut self, card: &PartCard) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.told("name", &card.name), CARD_COME);
        let lines_come = ease_out(self.told("lines", &card.lines), CARD_COME);
        let (width, pad) = (WIDTH * s, PAD * s);
        let inner = width - 2.0 * pad;
        let lines: Vec<String> = card.lines.iter().flat_map(|line| wrap(line, inner, sizing)).collect();
        let (pitch, head) = (sizing.units(LINE_PITCH), sizing.units(HEAD));
        let height = 2.0 * pad + head + lines.len() as f32 * pitch;
        let bottom = frame.footer_y() - sizing.units(CARD_UP);
        let right = frame.safe().max_x();
        let (left, top) = (right - width, bottom - height);
        let (ink, accent) = (self.colour(keys::INK, 0.80), self.colour(keys::ACCENT, 1.0));
        let plate = Rect::new(left + width / 2.0, top + height / 2.0, width, height);
        let rule = Rect::new(left + 17.0 * s, top, 34.0 * s, 2.5 * s);
        self.shape(Shape::new().upright().slab(plate, ink).slab(rule, accent));
        let (inside, y) = (left + pad, top + pad);
        let name = Label::display(card.name.to_uppercase(), NAME_SIZE).fitted(inner, sizing).opacity(come);
        self.text(name, (inside, y + head * 0.4), Align::Left);
        for (i, line) in lines.into_iter().enumerate() {
            let label = Label::label(line, LINE_SIZE).opacity(0.86 * lines_come);
            self.text(label, (inside, y + head + (i as f32 + 0.5) * pitch), Align::Left);
        }
    }

    /// The word of `mark` with its right end at `at`. Returns the room it takes from the name beside it.
    pub(super) fn mark_word(&mut self, mark: PartMark, at: (f32, f32), come: f32) -> f32 {
        let Some((word, _)) = told(mark) else { return 0.0 };
        let (ground, text) = match mark {
            PartMark::Installed | PartMark::Won | PartMark::Done => ((keys::SUCCESS, 0.92), keys::ON_ACCENT),
            PartMark::Locked => ((keys::TEXT, 0.20), keys::TEXT),
            _ => ((keys::ACCENT, 1.0), keys::ON_ACCENT),
        };
        self.chip(word, ground, text, at, come)
    }

    /// `word` in the colour `text` on a small slab of `ground` (a colour and its alpha), its right end at `at`. Returns
    /// the room it takes from what stands beside it.
    pub(super) fn chip(
        &mut self,
        word: String,
        ground: (&str, f32),
        text: &'static str,
        at: (f32, f32),
        come: f32,
    ) -> f32 {
        let (s, sizing) = (self.frame().scale(), self.frame().sizing());
        let label = Label::display(word.to_uppercase(), 11.0);
        let width = label.width(sizing) + 12.0 * s;
        let chip = Rect::new(at.0 - width / 2.0, at.1, width, sizing.units(16.0));
        let ground = self.colour(ground.0, ground.1 * come);
        self.shape(Shape::new().slab(chip, ground));
        self.text(label.colour(text).opacity(come), (chip.x, chip.y), Align::Centre);
        width + 10.0 * s
    }
}

#[cfg(test)]
#[path = "shop_tests.rs"]
mod tests;
