//! What free roam and the places add in the `Banner` slot: the discovery chips of the places near the car, and the entry
//! prompt of the place it stands in.
//!
//! - **Discovery chips**, in the top-left column: the kind (a race's type, or `Nearby`) with the distance, and the name (a
//!   race's track, or the kind of place), nearest first ([`discovery`](super::discovery)). Only in free roam.
//! - **Entry prompt**, at the bottom centre where the player looks when stopping: the place's name and, where Interact
//!   enters or leaves it, the live binding's key cap and the action's word (`ui/prompts.rs`), so a remapped key or a
//!   controller shows what the player has to press. A prompt that is only information (a locked race) shows the
//!   world's line as it is. It fades with the world's own timing.

use blackbox_ui::Rect;

use super::super::feed::CustomFeed;
use super::super::layout::Anchor;
use super::super::map::cue;
use super::super::memory::Frame;
use super::super::mode::{Detail, HudMode};
use super::super::parts::{Parts, centred, edges, left};
use super::super::shape::{Shape, ease_out};
use super::super::text::{Label, size};
use super::super::tokens::{Motion, keys, ramp};
use super::super::words::{distance_near, place, race_type, track_name};
use super::GAP;
use super::discovery::Chip;
use super::extras;
use crate::hud::{EntryAction, NavMarkerKind};
use crate::i18n::t;

/// A discovery chip's size at scale 1, and its name's.
const CHIP: (f32, f32) = (166.0, 27.0);
const CHIP_NAME: f32 = 14.0;
/// The entry prompt at scale 1: its size, how far up it sits, its title's and its line's sizes, the key cap's height and
/// the room after it.
const PROMPT: (f32, f32) = (310.0, 42.0);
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
    let mut top = cue::taken(&feed.hud) + extras::taken(feed);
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

/// The mode's name at the bottom centre for a moment as free roam begins. It gives way to an entry prompt, and the Minimal preset leaves it out.
pub fn caption(parts: &mut Parts<'_>, feed: &CustomFeed, frame: &Frame, motion: &Motion) {
    if feed.hud.context.entry.is_some() || Detail::of(&feed.settings) == Detail::Minimal {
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
    let (s, t) = (parts.scale(), feed.settings.text_size);
    let rect = parts.place(Anchor::BottomCentre, (0.0, -PROMPT_RAISE), (PROMPT.0, PROMPT.1 * t));
    parts.band(rect, keys::ACCENT);
    let split = rect.min_y() + 0.54 * rect.h;
    let title = Label::display(entry.title.to_uppercase(), PROMPT_SIZE).justify(centred());
    let title = parts.fitted(title, 0.8 * rect.w);
    parts.bare(title, edges(rect.min_x(), rect.min_y(), rect.max_x(), split));
    let line = edges(rect.min_x(), split - s, rect.max_x(), rect.max_y() - 3.0 * s);
    let (Some(action), Some(key)) = (entry.action, feed.interact.as_ref()) else {
        let label = Label::label(entry.line.clone(), LINE_SIZE).colour(keys::TEXT_SECONDARY).justify(centred());
        parts.bare(label, line);
        return;
    };
    let word = match action {
        EntryAction::GoIn => t!("hud-entry-action-go-in"),
        EntryAction::Leave => t!("hud-entry-action-leave"),
    };
    let word = Label::label(word.to_uppercase(), LINE_SIZE).colour(keys::ACCENT).justify(left());
    // The key cap and the word are centred as one.
    let (cap, word_width) = (parts.key_width(key, KEY), parts.width(&word));
    let start = line.x - (cap + KEY_GAP * s + word_width) / 2.0;
    parts.key(key, Rect::new(start + cap / 2.0, line.y, cap, KEY * s));
    let x = start + cap + KEY_GAP * s;
    parts.bare(word, edges(x, line.min_y(), x + word_width, line.max_y()));
}

/// A discovery chip in `rect`: a leaning mark, the kind over the name, and the distance beside the kind.
fn chip_card(parts: &mut Parts<'_>, rect: Rect, chip: &Chip, feed: &CustomFeed) {
    let s = parts.scale();
    parts.shade(rect);
    let mark = Rect::new(rect.min_x() + 1.5 * s, rect.y, 3.0 * s, rect.h);
    parts.shape(Shape::new().slab(mark, parts.colour(keys::ACCENT, 1.0)));
    let (heading, name) = chip_words(chip);
    let split = rect.min_y() + 0.4 * rect.h;
    let x = mark.max_x() + 7.0 * s;
    let distance = distance_near(chip.distance_m, feed.units);
    let heading = format!("{}  {distance}", heading.to_uppercase());
    let heading = Label::heading(heading, size::HEADING).justify(left());
    parts.bare(heading, edges(x, rect.min_y(), rect.max_x(), split));
    let name = parts.fitted(Label::display(name.to_uppercase(), CHIP_NAME).justify(left()), rect.max_x() - x);
    parts.bare(name, edges(x, split, rect.max_x(), rect.max_y()));
}

/// The words of a chip: a race's type over its track's name, or `Nearby` over the kind of place.
pub fn chip_words(chip: &Chip) -> (String, String) {
    match (chip.kind, &chip.name) {
        (NavMarkerKind::Race(kind), Some(event)) => (race_type(kind), track_name(event)),
        (kind, _) => (t!("hud-discovery-nearby"), place(kind)),
    }
}
