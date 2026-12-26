//! A rival's picture and facts in the Custom look: the wanted card at the right of the Blacklist, and the bio page
//! (`MenuStyle::Rival`) that shows one rival in full. Both read a `MenuValue::Rival`: a tall dark sheet under a strip of
//! barrier tape, the picture large, and the rank huge over its corner.

use blackbox_ui::{Component, Image, Rect};

use super::blacklist::{BlacklistFrame, picture_tint, rival_at, status_look, status_text};
use super::dialog::{tape, wrap};
use super::{Align, Parts};
use crate::hud::game_word;
use crate::i18n::t;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuList, RivalInfo, RivalStatus};

/// The language label of the Blacklist's bounty: `BL_BOUNTY`.
const LABEL_BOUNTY: u32 = 0x582C_4C0D;

/// The card: the room inside it, the largest its picture gets, its tape's height, and its text sizes, at scale 1.
const CARD_PAD: f32 = 16.0;
const CARD_PICTURE: f32 = 230.0;
const CARD_TAPE: f32 = 7.0;
const NAME_SIZE: f32 = 32.0;
const RANK_SIZE: f32 = 86.0;
const ALIAS_SIZE: f32 = 13.0;
const VALUE_SIZE: f32 = 17.0;
/// The distance from a fact's heading to its value, and between two facts, at text size 1.
const FACT_DROP: f32 = 16.0;
const FACT_PITCH: f32 = 40.0;
/// The bio page: the picture's side, the gap to the text column, the bio's line distance, at scale 1.
const BIO_PICTURE: f32 = 250.0;
const BIO_GAP: f32 = 30.0;
const BIO_PITCH: f32 = 18.0;
/// The bio's text size: the dialog message's, which `wrap` measures at.
const BIO_SIZE: f32 = 13.0;
/// How long a rival's sheet takes to settle after the selection reached it.
const SETTLE_SECS: f32 = 0.22;

impl Parts<'_, '_> {
    /// A rival's card in `area`: the picture with the rank over its corner, then the name, the alias, the bounty and
    /// the status.
    pub(super) fn rival_card(&mut self, name: &str, info: &RivalInfo, area: Rect) {
        let frame = self.frame();
        let (s, sizing) = (frame.scale(), frame.sizing());
        let come = ease_out(self.told("rival", (info.rank, name)), SETTLE_SECS);
        let (ink, accent) = (self.colour(keys::INK, 1.0), self.colour(keys::ACCENT, 1.0));
        self.shape(Shape::new().upright().down(area, fade(ink, 0.88), fade(ink, 0.70)));
        let strip = Rect::new(area.x, area.min_y(), area.w, CARD_TAPE * s);
        self.shape(tape(strip, accent, ink));
        let pad = CARD_PAD * s;
        let side = (CARD_PICTURE * s).min(area.w - 2.0 * pad).min(area.h * 0.58).max(0.0);
        let top = area.min_y() + CARD_TAPE * s + pad;
        let slide = 14.0 * s * (1.0 - come);
        let picture = Rect::new(area.max_x() - pad - side / 2.0 + slide, top + side / 2.0, side, side);
        self.rival_picture(info, picture, come);
        let left = area.min_x() + pad;
        self.rank(info.rank, (left, picture.max_y() - sizing.units(RANK_SIZE) * 0.36), come);
        let room = area.w - 2.0 * pad;
        let mut y = picture.max_y() + sizing.units(NAME_SIZE) * 0.72;
        let title = Label::display(name.to_uppercase(), NAME_SIZE).fitted(room, sizing).opacity(come);
        self.text(title, (left, y), Align::Left);
        if !info.alias.is_empty() {
            y += sizing.units(NAME_SIZE * 0.5 + ALIAS_SIZE * 0.6);
            let alias = Label::label(info.alias.clone(), ALIAS_SIZE).colour(keys::TEXT_SECONDARY).opacity(come);
            self.text(alias, (left, y), Align::Left);
        }
        y += sizing.units(FACT_PITCH * 0.72);
        let bounty = game_word(LABEL_BOUNTY, "Bounty");
        self.fact(&bounty, Label::stencil(info.bounty.clone(), VALUE_SIZE), (left, y));
        let (colour, alpha) = status_look(info.status);
        let status = Label::display(status_text(info.status).to_uppercase(), VALUE_SIZE).colour(colour).opacity(alpha);
        self.fact(&t!("race-rival-status"), status, (left + room / 2.0, y));
    }

    /// A rival's rank, huge, its left edge at `at`.
    pub(super) fn rank(&mut self, rank: u8, at: (f32, f32), come: f32) {
        let text = Label::stencil(rank.to_string(), RANK_SIZE).colour(keys::ACCENT).opacity(come);
        self.text(text, at, Align::Left);
    }

    /// A rival's picture, fading into the sheet at its foot. A rival not reached yet is dimmed.
    pub(super) fn rival_picture(&mut self, info: &RivalInfo, rect: Rect, come: f32) {
        if info.portrait == 0 {
            return;
        }
        let tint = fade(picture_tint(self.cx().skin, info.status == RivalStatus::Locked), come);
        let mut picture = Image::raw(info.portrait).with_tint(tint);
        picture.layout(self.cx(), rect);
        self.add(picture);
        let ink = self.colour(keys::INK, 0.9);
        let foot = edges(rect.min_x(), rect.max_y() - rect.h * 0.35, rect.max_x(), rect.max_y());
        self.shape(Shape::new().upright().down(foot, clear(ink), ink));
    }

    /// A short heading at `at`, with `value` under it.
    fn fact(&mut self, heading: &str, value: Label, at: (f32, f32)) {
        let drop = self.frame().sizing().units(FACT_DROP);
        let heading = Label::heading(heading.to_uppercase(), size::HEADING).colour(keys::TEXT_SECONDARY);
        self.text(heading, at, Align::Left);
        self.text(value, (at.0, at.1 + drop), Align::Left);
    }

    /// The bio page: the title, the rival's picture on the left, and at its right the name, the alias, the car and the
    /// strength, then the bio wrapped to the room left, down to the footer.
    pub(super) fn rival_bio(&mut self, list: &MenuList) {
        let frame = self.frame();
        let rows = BlacklistFrame::of(&frame);
        self.backdrop(list.style, frame.safe().max_x(), true);
        self.heading(&list.title, rows.title_y());
        if let Some((entry, info)) = rival_at(list, 0) {
            let s = frame.scale();
            let side = BIO_PICTURE * s;
            let come = ease_out(self.pace().open - 0.03, SETTLE_SECS);
            let top = rows.top() + 10.0 * s;
            let picture = Rect::new(rows.left() + side / 2.0 - 20.0 * s * (1.0 - come), top + side / 2.0, side, side);
            self.rival_picture(info, picture, come);
            let (ink, accent) = (self.colour(keys::INK, 1.0), self.colour(keys::ACCENT, 1.0));
            self.shape(tape(Rect::new(picture.x, picture.max_y() + 5.0 * s, side, CARD_TAPE * s), accent, ink));
            self.rank(info.rank, (picture.min_x() + 10.0 * s, picture.max_y() - 34.0 * s), come);
            let x = picture.max_x() + BIO_GAP * s;
            let room = (frame.safe().max_x() - x).max(0.0);
            self.rival_text(&entry.label, info, &list.message, (x, room), (top, rows.bottom()));
        }
        self.footer(&list.hints);
    }

    /// The bio page's text column at `x`, `room` wide, from `top`: the name and the facts, then the bio, stopping at
    /// `bottom`.
    fn rival_text(
        &mut self,
        name: &str,
        info: &RivalInfo,
        bio: &str,
        (x, room): (f32, f32),
        (top, bottom): (f32, f32),
    ) {
        let sizing = self.frame().sizing();
        let mut y = top + sizing.units(NAME_SIZE) / 2.0;
        self.text(Label::display(name.to_uppercase(), NAME_SIZE + 6.0).fitted(room, sizing), (x, y), Align::Left);
        let facts = [
            (t!("race-rival-alias"), &info.alias),
            (t!("race-rival-car"), &info.car),
            (t!("race-rival-strength"), &info.strength),
        ];
        y += sizing.units(NAME_SIZE);
        for (heading, value) in facts {
            if value.is_empty() {
                continue;
            }
            let value = Label::label(value.clone(), VALUE_SIZE).fitted(room, sizing).colour(keys::TEXT);
            self.fact(&heading, value, (x, y));
            y += sizing.units(FACT_PITCH);
        }
        let pitch = sizing.units(BIO_PITCH);
        for line in wrap(bio, room, sizing) {
            if y > bottom {
                return;
            }
            self.text(Label::label(line, BIO_SIZE).colour(keys::TEXT).opacity(0.84), (x, y), Align::Left);
            y += pitch;
        }
    }
}
