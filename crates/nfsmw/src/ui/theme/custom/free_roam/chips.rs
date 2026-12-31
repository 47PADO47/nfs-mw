//! What free roam and the places add in the `Banner` slot: the discovery chips of the places near the car, and the entry
//! prompt of the place it stands in. The chips and the mode's caption are free-roam extras (`free_roam_extras`); the
//! prompt always shows, as the original's does.
//!
//! - **Discovery chips**, in the top-left column: the kind (a race's type, or `Nearby`) with the distance, and the name (a
//!   race's track, or the kind of place), nearest first ([`discovery`](super::discovery)). Only in free roam.
//! - **Entry prompt**, at the bottom centre where the player looks when stopping: the place's name and, where Interact
//!   enters or leaves it, the live binding's key cap and the action's word (`ui/prompts.rs`), so a remapped key or a
//!   controller shows what the player has to press. A prompt that is only information (a locked race) shows the
//!   world's line as it is. It fades with the world's own timing.
//! - **New message**, in the prompt's place for the six seconds the original shows the phone's logo with its button: the
//!   key that opens the inbox. The prompt of a place comes first.

use blackbox_ui::{DEFAULT_Z, Rect};

use super::super::feed::CustomFeed;
use super::super::layout::Anchor;
use super::super::map::cue;
use super::super::memory::Frame;
use super::super::mode::HudMode;
use super::super::notify::icon::icon;
use super::super::parts::{Card, Parts, centred, edges, left};
use super::super::shape::{ease_out, leaned};
use super::super::text::Label;
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::{distance_near, place, race_type, track_name};
use super::GAP;
use super::discovery::Chip;
use super::extras;
use crate::hud::{EntryAction, NavMarkerKind};
use crate::i18n::t;
use crate::ui::prompts::Prompt;

/// A discovery chip at scale 1: its size, its icon's tile and the icon, and the sizes of the name and of the line under it.
const CHIP: (f32, f32) = (168.0, 28.0);
const CHIP_TILE: f32 = 26.0;
const CHIP_ICON: f32 = 14.0;
const CHIP_NAME: f32 = 13.0;
const CHIP_LINE: f32 = 9.5;
/// The entry prompt at scale 1: its size, how far up it sits, its title's and its line's sizes, the key cap's height and
/// the room after it.
const PROMPT: (f32, f32) = (290.0, 44.0);
const PROMPT_RAISE: f32 = 30.0;
const PROMPT_SIZE: f32 = 19.0;
const LINE_SIZE: f32 = 13.0;
const KEY: f32 = 15.0;
const KEY_GAP: f32 = 7.0;

/// The free-roam caption at scale 1: its box and text size, how long it stays, and how long it then takes to go.
const CAPTION: (f32, f32) = (160.0, 14.0);
const CAPTION_SIZE: f32 = 11.0;
const CAPTION_SECS: f32 = 4.0;
const CAPTION_GO_SECS: f32 = 1.5;

/// Draws the discovery chips for the frame, in free roam, under the route's line and the extras.
pub fn draw(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, motion: &Motion) {
    if !feed.settings.free_roam_extras {
        return;
    }
    let mut top = cue::taken(feed) + extras::taken(feed);
    let roaming = frame.opacity(|mode| mode == HudMode::FreeRoam, motion);
    for chip in &frame.chips {
        let fade = roaming * chip.opacity(frame.now, motion);
        if fade <= 0.0 {
            continue;
        }
        parts.fade(fade);
        let slide = -2.0 * motion.slide_distance * (1.0 - ease_out(frame.age(chip.since), 1.5 * motion.slide));
        let rect = parts.place(Anchor::TopLeft, (slide, top), (CHIP.0, CHIP.1 * feed.settings.text_size));
        chip_card(parts, rect, chip, feed);
        top += CHIP.1 * feed.settings.text_size + GAP;
    }
}

/// The mode's name at the bottom centre for a moment as free roam begins. It gives way to an entry prompt.
pub fn caption(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, motion: &Motion) {
    if feed.hud.context.entry.is_some() || !feed.settings.free_roam_extras {
        return;
    }
    let roaming = frame.opacity(|mode| mode == HudMode::FreeRoam, motion);
    let shown = roaming * (1.0 - ramp(frame.clock.age(frame.now) - CAPTION_SECS, CAPTION_GO_SECS));
    if shown <= 0.0 {
        return;
    }
    parts.fade(shown);
    let rect = parts.place(Anchor::BottomCentre, (0.0, 0.0), CAPTION);
    parts.bare(Label::heading(t!("hud-mode-free-roam").to_uppercase(), CAPTION_SIZE).justify(centred()), rect);
}

/// The entry prompt at the bottom centre, in any mode it is up in: the place's name over the live binding's key cap and
/// what it does, or over the world's line where the place cannot be entered.
pub fn entry(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, motion: &Motion) {
    let Some(entry) = &feed.hud.context.entry else { return };
    parts.fade(frame.opacity(|mode| mode != HudMode::Hidden, motion) * entry.opacity);
    let detail = entry.action.is_none().then_some(entry.line.as_str());
    let line = prompt(parts, feed, &entry.title, detail);
    let (Some(action), Some(key)) = (entry.action, feed.interact.as_ref()) else {
        let label = Label::label(entry.line.clone(), LINE_SIZE).colour(keys::TEXT_SECONDARY).justify(centred());
        parts.text(parts.fitted(label, 0.94 * line.w), line);
        return;
    };
    let word = match action {
        EntryAction::GoIn => t!("hud-entry-action-go-in"),
        EntryAction::Leave => t!("hud-entry-action-leave"),
    };
    press(parts, key, &word, line);
}

/// The message that has just arrived, where the entry prompt sits: what it is over the key that opens the inbox.
pub fn letter(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, motion: &Motion) {
    let Some(letter) = frame.marks.letter.filter(|_| feed.hud.context.entry.is_none()) else { return };
    let age = frame.age(letter.since);
    let shown = match (letter.value, letter.previous) {
        (true, _) => ramp(age, motion.fade_in),
        (false, Some(true)) => 1.0 - ramp(age, motion.fade_out),
        (false, _) => 0.0,
    };
    let shown = shown * frame.opacity(|mode| mode != HudMode::Hidden, motion);
    if shown <= 0.0 {
        return;
    }
    parts.fade(shown);
    let line = prompt(parts, feed, &t!("hud-letter"), None);
    if let Some(key) = &feed.inbox {
        press(parts, key, &t!("hud-letter-read"), line);
    }
}

/// The panel at the bottom centre with `title` on it. Returns the place of the line under the title.
fn prompt(parts: &mut Parts<'_>, feed: &CustomFeed, title: &str, detail: Option<&str>) -> Rect {
    let (s, t) = (parts.scale(), feed.settings.text_size);
    let width = detail.map_or(PROMPT.0, |text| {
        let label = Label::label(text.to_owned(), LINE_SIZE);
        (parts.width(&label) / s + 28.).clamp(PROMPT.0, 460.)
    });
    let rect = parts.place(Anchor::BottomCentre, (0.0, -PROMPT_RAISE), (width, PROMPT.1 * t));
    parts.band(rect, keys::ACCENT);
    let split = rect.min_y() + 0.54 * rect.h;
    let title = Label::display(title.to_uppercase(), PROMPT_SIZE).justify(centred());
    let title = parts.fitted(title, 0.8 * rect.w);
    parts.text(title, edges(rect.min_x(), rect.min_y(), rect.max_x(), split));
    edges(rect.min_x(), split - s, rect.max_x(), rect.max_y() - 3.0 * s)
}

/// The cap of `key` and what it does, in the middle of `line`.
fn press(parts: &mut Parts<'_>, key: &Prompt, word: &str, line: Rect) {
    let s = parts.scale();
    let word = Label::label(word.to_uppercase(), LINE_SIZE).colour(keys::ACCENT).justify(left());
    // The key cap and the word are centred as one.
    let (cap, word_width) = (parts.key_width(key, KEY), parts.width(&word));
    let start = line.x - (cap + KEY_GAP * s + word_width) / 2.0;
    parts.key(key, Rect::new(start + cap / 2.0, line.y, cap, KEY * s));
    let x = start + cap + KEY_GAP * s;
    parts.text(word, edges(x, line.min_y(), x + word_width, line.max_y()));
}

/// A discovery chip in `rect`: the place's icon on a tile, its name, and under it the kind and the distance.
fn chip_card(parts: &mut Parts<'_>, rect: Rect, chip: &Chip, feed: &CustomFeed) {
    let s = parts.scale();
    let faces = parts.card(rect, Card { tab: CHIP_TILE, key: keys::ACCENT, solid: false, z: DEFAULT_Z });
    let ink = parts.colour(faces.icon, 1.0);
    let side = CHIP_ICON * s;
    parts.push(icon(chip_icon(chip.kind), Rect::new(faces.tab.x, faces.tab.y, side, side), ink, DEFAULT_Z));
    let (heading, name) = chip_words(chip);
    let row = |from: f32, to: f32| {
        let (text, top) = (faces.text, rect.min_y());
        leaned(edges(text.min_x(), top + from * rect.h, text.max_x(), top + to * rect.h), rect.y)
    };
    let name = Label::display(name.to_uppercase(), CHIP_NAME).justify(left());
    let name = parts.fitted(name, faces.text.w);
    parts.text(name, row(0.08, 0.58));
    let line = format!("{heading}  \u{b7}  {}", distance_near(chip.distance_m, feed.units));
    parts.text(Label::label(line, CHIP_LINE).colour(keys::TEXT_SECONDARY).justify(left()), row(0.52, 0.94));
}

/// The icon of a kind of place (`notify/icon/`).
fn chip_icon(kind: NavMarkerKind) -> &'static str {
    match kind {
        NavMarkerKind::Race(_) => "lap",
        NavMarkerKind::SafeHouse => "house",
        NavMarkerKind::AutoShop => "wrench",
        NavMarkerKind::CarLot => "car",
    }
}

/// The words of a chip: a race's type and its track's name, or `Nearby` and the kind of place.
pub fn chip_words(chip: &Chip) -> (String, String) {
    match (chip.kind, &chip.name) {
        (NavMarkerKind::Race(kind), Some(event)) => (race_type(kind), track_name(event)),
        (kind, _) => (t!("hud-discovery-nearby"), place(kind)),
    }
}
