//! The page about one rival (`MenuStyle::Rival`): the game's own picture of them over the whole window, and their words at
//! its dark side: the rank over the page, and at the foot the name, the alias, the car, the strength and the bio.
//!
//! A new rival is introduced first, in the time of the game's own page and on its sounds
//! ([`crate::ui::theme::rival_intro`]): two lines hit the dark picture and are whipped away, the rival is lit, the rank hits
//! and the name sweeps in, and the facts come under it. Without motion the same parts fade in at the same times. A page
//! that was opened from a menu is simply there.

use blackbox_ui::Rect;

use super::backdrop::Come;
use super::blacklist::{BlacklistFrame, rival_at};
use super::dialog::wrap;
use super::story::COVER_ASPECT;
use super::{Align, MenuLook, Parts};
use crate::hud::game_word;
use crate::i18n::t;
use crate::ui::theme::custom::art;
use crate::ui::theme::custom::parts::edges;
use crate::ui::theme::custom::shape::{Shape, clear, deep, ease_back, ease_out};
use crate::ui::theme::custom::strike::{Pose, SETTLE_S, pose};
use crate::ui::theme::custom::text::{Label, size};
use crate::ui::theme::custom::tokens::{Motion, fade, keys, ramp};
use crate::ui::theme::{MenuEntry, MenuIcon, MenuList, RivalInfo, rival_intro};

/// The game's words over a new rival.
const LABEL_NEXT: u32 = 0x3DF6_6AC8;

/// The column of words: its most width at scale 1, and the share of the window it may take beside the rival.
const COLUMN: f32 = 390.0;
const COLUMN_SHARE: f32 = 0.46;
/// The sizes of the words, and the distances between them up from the bio's first line.
const NAME: f32 = 56.0;
const ALIAS: f32 = 21.0;
const VALUE: f32 = 17.0;
/// The bio's size is what `wrap` measures at.
const BIO: f32 = 13.0;
const BIO_PITCH: f32 = 18.0;
const FACTS_UP: f32 = 44.0;
const FACT_DROP: f32 = 17.0;
const ALIAS_UP: f32 = 34.0;
const NAME_UP: f32 = 37.0;
/// The share of the column the car has; the strength has the rest.
const CAR_SHARE: f32 = 0.58;
/// The shade under the words: its alpha, and the shares of the window where it starts to clear and where it is gone.
const SHADE: f32 = 0.84;
const SHADE_FULL: f32 = 0.30;
const SHADE_GONE: f32 = 0.66;
const FOOT: f32 = 100.0;
/// How dark the rival stands before they are lit, and the flash of that moment.
const UNLIT: f32 = 0.62;
const FLASH: f32 = 0.16;
/// How far in a title that hits is on its first frame, seconds: it is read on its sound and not after it.
const TITLE_AHEAD: f32 = 0.06;
/// How the picture creeps while the page is up.
const CREEP: f32 = 0.03;
const CREEP_SECS: f32 = 12.0;
/// The lines of the introduction: their size, their places over and under the middle, and how they are whipped away.
const LINE: f32 = 62.0;
const LINES: [f32; 2] = [-34.0, 28.0];
const WHIP_SECS: f32 = 0.14;
const WHIP: f32 = 190.0;
/// The rival's tag, sprayed over the picture: its middle from the window's, its size, and how long the spraying takes.
const TAG: (f32, f32, f32, f32) = (226.0, 148.0, 172.0, 67.0);
const TAG_SECS: f32 = 0.24;

/// How long ago each part of the page came, seconds; less than 0 for one still to come.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Beats {
    picture: f32,
    lit: f32,
    title: f32,
    name: f32,
    tag: f32,
    room: f32,
    facts: f32,
}

impl Beats {
    /// The beats of the page of `info`, which has been up for `open`.
    fn of(info: &RivalInfo, open: f32) -> Self {
        let Some(age) = info.introduced else {
            let there = open + rival_intro::TOLD;
            let (name, tag, facts) = (open - 0.03, open - 0.12, open - 0.07);
            return Self { picture: open, lit: there, title: open, name, tag, room: there, facts };
        };
        Self {
            picture: age - rival_intro::PICTURE,
            lit: age - rival_intro::LIT,
            title: age - rival_intro::TITLE,
            name: age - rival_intro::NAME,
            tag: age - rival_intro::TAG,
            room: age - rival_intro::ROOM,
            facts: age - rival_intro::FACTS,
        }
    }
}

impl Parts<'_, '_> {
    pub(super) fn rival_bio(&mut self, list: &MenuList) {
        let frame = self.frame();
        self.backdrop(list.style, frame.safe().max_x(), true);
        let Some((entry, info)) = rival_at(list, 0) else {
            self.heading(&list.title, BlacklistFrame::of(&frame).title_y());
            return self.footer(&list.hints);
        };
        let beats = Beats::of(info, self.pace().open);
        self.rival_scene(info, &beats);
        if let Some(age) = info.introduced {
            self.next_rival(&list.title, age);
        }
        if beats.title >= 0.0 {
            let come = match info.introduced {
                Some(_) => Come { open: beats.title + TITLE_AHEAD, size: self.slam(beats.title).size },
                None => Come::plain(beats.title),
            };
            self.heading_as(&list.title, BlacklistFrame::of(&frame).title_y(), come);
        }
        self.rival_words(entry, info, &list.message, &beats);
        if beats.facts >= 0.0 || info.introduced.is_none() {
            self.footer(&list.hints);
        }
        // The page goes dark as it is left.
        if list.scroll > 0.0 {
            let ink = self.colour(keys::INK, list.scroll.min(1.0));
            self.shape(Shape::new().upright().slab(frame.window(), ink));
        }
    }

    fn moves(&self) -> bool {
        !MenuLook::from_skin(self.cx().skin).reduce_motion()
    }

    /// How words that hit the screen `age` seconds ago stand.
    fn slam(&self, age: f32) -> Pose {
        pose(age.min(SETTLE_S), 1.0, false, &Motion::of(!self.moves()))
    }

    /// The rival's picture over the window, dark until they are lit, under the shade of the words, with their tag on it.
    fn rival_scene(&mut self, info: &RivalInfo, beats: &Beats) {
        let (frame, moves) = (self.frame(), self.moves());
        let (s, window) = (frame.scale(), frame.window());
        let ink = self.colour(keys::INK, 1.0);
        if info.introduced.is_some() {
            self.shape(Shape::new().upright().slab(window, ink));
        }
        let come = ease_out(beats.picture, 0.30);
        let creep = CREEP * (beats.picture / CREEP_SECS).clamp(0.0, 1.0);
        let hit = match beats.lit >= 0.0 {
            true => 0.06 * (1.0 - ease_out(beats.lit, 0.32)),
            false => 0.0,
        };
        let grow = match moves {
            true => 1.0 + creep + hit,
            false => 1.0,
        };
        match info.scene {
            0 => self.portrait(info.portrait, come),
            scene => {
                let height = window.h.max(window.w / COVER_ASPECT) * grow;
                // Heads are near the picture's top, so most of what has no room is cut at its foot.
                let y = window.min_y() + height / 2.0 - (height - window.h) * 0.2;
                let picture = MenuIcon { texture: scene, uv: [0.0, 0.0, 1.0, 1.0] };
                self.plain(picture, Rect::new(window.x, y, height * COVER_ASPECT, height), come);
            }
        }
        let unlit = UNLIT * (1.0 - ease_out(beats.lit, 0.16));
        let dark = SHADE * (0.45 + 0.55 * ease_out(beats.title, 0.3)) * come;
        let (top, foot) = (window.min_y(), window.max_y());
        let at = |share: f32| window.min_x() + window.w * share;
        let grain = [255, 255, 255, (15.0 * come) as u8];
        let shade = Shape::new()
            .upright()
            .slab(window, fade(ink, unlit))
            .across(edges(window.min_x(), top, at(SHADE_FULL), foot), fade(ink, dark), fade(ink, dark * 0.86))
            .across(edges(at(SHADE_FULL), top, at(SHADE_GONE), foot), fade(ink, dark * 0.86), clear(ink))
            .down(edges(window.min_x(), foot - FOOT * s, window.max_x(), foot), clear(ink), fade(ink, 0.88 * come))
            .part_of(
                art::GRIT,
                edges(window.min_x(), top, at(SHADE_GONE), foot),
                [0.0, 0.0, 1.0, 0.9],
                [grain, clear(grain), clear(grain), grain],
            );
        self.shape(shade);
        if info.tag != 0 && beats.tag > 0.0 {
            let sprayed = ease_out(beats.tag, TAG_SECS);
            let (x, y, width, height) = TAG;
            let left = window.x + (x - width / 2.0) * s;
            let rect = Rect::new(left + width * s * sprayed / 2.0, window.y + y * s, width * s * sprayed, height * s);
            self.plain(MenuIcon { texture: info.tag, uv: [0.0, 0.0, sprayed, 1.0] }, rect, 0.94);
        }
        if beats.lit >= 0.0 && moves && !self.reduces_flashes() {
            let flash = self.colour(keys::TEXT, FLASH * (1.0 - ramp(beats.lit, 0.22)));
            self.shape(Shape::new().upright().slab(window, flash));
        }
    }

    /// The cut-out of a rival whose files have no picture for the window, on its foot.
    fn portrait(&mut self, portrait: u32, come: f32) {
        if portrait == 0 {
            return;
        }
        let window = self.frame().window();
        let side = window.h * 0.86;
        let rect = Rect::new(window.x + window.w * 0.24, window.max_y() - side / 2.0, side, side);
        self.plain(MenuIcon { texture: portrait, uv: [0.0, 0.0, 1.0, 1.0] }, rect, come);
    }

    /// The two lines that open an introduction `age` seconds old: that there is a next rival, and the rank.
    fn next_rival(&mut self, title: &str, age: f32) {
        let (frame, moves) = (self.frame(), self.moves());
        let (s, sizing, window) = (frame.scale(), frame.sizing(), frame.window());
        let (left, room) = (frame.text_left(), self.column());
        let next = game_word(LABEL_NEXT, "Next rival");
        let lines = [
            (next.as_str(), rival_intro::NEXT, rival_intro::NEXT_GOES, keys::TEXT),
            (title, rival_intro::LIST, rival_intro::LIST_GOES, keys::ACCENT),
        ];
        for ((words, comes, goes, colour), y) in lines.into_iter().zip(LINES) {
            if age < comes || age >= goes + WHIP_SECS {
                continue;
            }
            let gone = ramp(age - goes, WHIP_SECS).powi(2);
            let pose = self.slam(age - comes);
            let label = Label::stencil(words.to_uppercase(), LINE).colour(colour).fitted(room, sizing);
            let whip = match moves {
                true => WHIP * s * gone,
                false => 0.0,
            };
            let at = (left + label.width(sizing) / 2.0 + pose.shake.0 * s - whip, window.y + sizing.units(y));
            let size = label.size() * pose.size;
            let label = Label::stencil(words.to_uppercase(), size).colour(colour).opacity(pose.opacity * (1.0 - gone));
            self.text(label, (at.0, at.1 + pose.shake.1 * s), Align::Centre);
        }
        let along = ease_out(age - rival_intro::LIST - 0.08, 0.24);
        let gone = ramp(age - rival_intro::LIST_GOES, WHIP_SECS);
        if along > 0.0 && gone < 1.0 {
            let accent = self.colour(keys::ACCENT, 1.0 - gone);
            let width = room * 0.92 * along;
            let y = window.y + sizing.units(LINES[1] + LINE * 0.5);
            let stroke = Rect::new(left - 10.0 * s + width / 2.0, y, width, sizing.units(13.0));
            let ends = [accent, deep(accent), deep(accent), accent];
            self.shape(Shape::new().part_of(art::BRUSH, stroke, [0.0, 0.0, along, 1.0], ends));
        }
    }

    /// How wide the column of words is.
    fn column(&self) -> f32 {
        let frame = self.frame();
        let window = frame.window();
        (COLUMN * frame.scale()).min(window.min_x() + window.w * COLUMN_SHARE - frame.text_left()).max(0.0)
    }

    /// The name and the alias, and under them the facts and the bio, which ends at the foot of the page.
    fn rival_words(&mut self, entry: &MenuEntry, info: &RivalInfo, bio: &str, beats: &Beats) {
        if beats.name <= 0.0 {
            return;
        }
        let (frame, moves) = (self.frame(), self.moves());
        let (s, sizing, left, room) = (frame.scale(), frame.sizing(), frame.text_left(), self.column());
        let rows = BlacklistFrame::of(&frame);
        let pitch = sizing.units(BIO_PITCH);
        let lines: Vec<String> = wrap(bio, room, sizing).into_iter().filter(|line| !line.is_empty()).collect();
        let over = sizing.units(FACTS_UP + ALIAS_UP + NAME_UP);
        let least = rows.top() + sizing.units(NAME / 2.0) + over;
        let first = (rows.bottom() - pitch * (lines.len() as f32 - 0.5)).max(least);
        // Until the facts come the name stands where they will be.
        let low = (rows.bottom() - sizing.units(ALIAS / 2.0) - (first - sizing.units(FACTS_UP + ALIAS_UP))).max(0.0);
        let down = low * (1.0 - ease_out(beats.room, 0.34));
        let slide = |age: f32, way: f32| match moves {
            true => way * s * (1.0 - ease_back(age, 0.20)),
            false => 0.0,
        };
        let facts = first - sizing.units(FACTS_UP);
        let alias = facts - sizing.units(ALIAS_UP);
        let name = Label::display(entry.label.to_uppercase(), NAME).fitted(room, sizing);
        let at = (left - slide(beats.name, 90.0), alias - sizing.units(NAME_UP) + down);
        self.text(name.opacity(ease_out(beats.name, 0.12)), at, Align::Left);
        let age = beats.name - 0.07;
        let words = Label::stencil(info.alias.to_uppercase(), ALIAS).fitted(room, sizing).colour(keys::ACCENT);
        self.text(words.opacity(ease_out(age, 0.12)), (left - slide(age, 60.0), alias + down), Align::Left);

        let columns = [
            (t!("race-rival-car"), &info.car, 0.0, CAR_SHARE - 0.04),
            (t!("race-rival-strength"), &info.strength, CAR_SHARE, 1.0 - CAR_SHARE),
        ];
        for (i, (heading, value, from, share)) in columns.into_iter().enumerate() {
            let come = ease_out(beats.facts - 0.10 * i as f32, 0.22);
            if value.is_empty() || come <= 0.0 {
                continue;
            }
            let (x, y) = (left + room * from, facts + 8.0 * s * (1.0 - come));
            let heading = Label::heading(heading.to_uppercase(), size::HEADING).colour(keys::TEXT_SECONDARY);
            self.text(heading.opacity(come), (x, y), Align::Left);
            let value = Label::label(value.clone(), VALUE).fitted(room * share, sizing).opacity(come);
            self.text(value, (x, y + sizing.units(FACT_DROP)), Align::Left);
        }
        for (i, line) in lines.into_iter().enumerate() {
            let come = ease_out(beats.facts - 0.18 - 0.05 * i as f32, 0.26);
            let y = first + pitch * i as f32;
            if come <= 0.0 || y > rows.bottom() {
                return;
            }
            self.text(Label::label(line, BIO).opacity(0.88 * come), (left, y), Align::Left);
        }
    }
}

#[cfg(test)]
#[path = "rival_bio_tests.rs"]
mod tests;
