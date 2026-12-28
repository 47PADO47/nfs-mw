//! A rival's picture and facts in the Custom look: the wanted card at the right of the Blacklist, a tall dark sheet under a
//! strip of barrier tape, the picture large, and the rank huge over its corner. The page that shows one rival in full is
//! `rival_bio.rs`.

use blackbox_ui::{Component, Image, Rect};

use super::blacklist::{picture_tint, status_look, status_text};
use super::dialog::tape;
use super::{Align, Parts};
use crate::hud::game_word;
use crate::i18n::t;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, ease_out};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{RivalInfo, RivalStatus};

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
}
