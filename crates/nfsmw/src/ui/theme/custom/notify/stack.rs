//! The notification stack: up to two cards at the left-middle of the content box, growing downwards from
//! [`STACK_TOP`] of its height, left of the road (`docs/specs/custom-hud/layout.md` section 3,
//! `notifications.md` section 6).
//!
//! - **Order.** Top down, the most urgent first, then the oldest (the view's order): a Critical notice is the top
//!   card.
//! - **Look.** A slim leaning tick and the icon in the notice's colour, and light words on a dark ground that runs out
//!   towards the road. Critical is `critical` on a deeper ground, at least `SAFETY_OPACITY` whatever `opacity` says. High
//!   is in `caution`; Medium and below in the category's colour. Every card has its icon and its text, so no notice is
//!   told by colour alone.
//! - **Motion.** A notice slides in from the edge over `slide`, passing its place a little, and fades in over `fade_in`,
//!   while a light runs once over a High or a Critical one; it fades out over `fade_out` before it goes. Motion reduction
//!   leaves the fades only. A repeat folded into a notice keeps its age, so its entry does not replay; the count badge
//!   (`×3`) shows the repeats.

use blackbox_ui::Rect;
use blackbox_ui::notify::Priority;

use super::super::feed::NoticeView;
use super::super::layout::HudBox;
use super::super::parts::{Card, Parts, edges, left, right};
use super::super::shape::{Shape, clear, ease_back};
use super::super::text::{Label, Sizing, size};
use super::super::tokens::{Motion, SAFETY_OPACITY, keys, ramp};
use super::icon::icon;
use crate::hud::NoticeCategory;

/// The cards shown at most.
pub const MAX_PLATES: usize = 2;
/// Where the stack starts, as a fraction of the content box's height from its top.
pub const STACK_TOP: f32 = 0.40;
/// A card at scale 1, in HUD units: its width (the left quarter of a 16:9 box, clear of the road ahead), the icon's tab,
/// the room over and under its text, between its two lines and between cards, and the icon's side.
pub const WIDTH: f32 = 176.0;
const TAB: f32 = 19.0;
const PAD: f32 = 4.5;
const LINE_GAP: f32 = 1.0;
const GAP: f32 = 4.0;
const ICON: f32 = 12.0;
/// The title's size at scale 1.
const TITLE_SIZE: f32 = 13.0;
/// How far a notice travels in, as slide distances, and how long the light over an urgent one takes, seconds.
const TRAVEL: f32 = 3.0;
const SHEEN_SECS: f32 = 0.55;

/// The depths: the stack draws over the HUD's other zones, and a Critical card over everything in the layer.
const Z: f32 = 0.40;
const Z_CRITICAL: f32 = 0.30;

/// The rectangle of each card shown, top down (canvas units).
pub fn rects(notices: &[NoticeView], frame: &HudBox, sizing: Sizing) -> Vec<Rect> {
    let s = frame.scale();
    let content = frame.content();
    let left = frame.safe().min_x();
    let mut top = content.min_y() + STACK_TOP * content.h;
    let mut out = Vec::with_capacity(MAX_PLATES);
    for notice in notices.iter().take(MAX_PLATES) {
        let h = height(notice.secondary.is_some(), s, sizing);
        out.push(Rect::new(left + WIDTH * s / 2.0, top + h / 2.0, WIDTH * s, h));
        top += h + GAP * s;
    }
    out
}

/// A card's height at HUD scale `s`: the padding round one or two lines of text.
fn height(two_lines: bool, s: f32, sizing: Sizing) -> f32 {
    let second = match two_lines {
        true => LINE_GAP * s + sizing.units(size::NOTIFICATION_LINE),
        false => 0.0,
    };
    2.0 * PAD * s + sizing.units(TITLE_SIZE) + second
}

/// A notice's entry and exit fades, 0 to 1.
pub fn fade(notice: &NoticeView, motion: Motion) -> f32 {
    ramp(notice.age, motion.fade_in) * ramp(notice.remaining, motion.fade_out)
}

/// The least the HUD's opacity counts for under a notice of `priority`.
pub fn floor(priority: Priority) -> f32 {
    match priority {
        Priority::Critical => SAFETY_OPACITY,
        _ => 0.0,
    }
}

/// How far left of its place a notice `age` seconds old is, in canvas units at HUD scale `s`: it eases in over `slide`,
/// and is in place at once with motion reduction.
pub fn slide(age: f32, motion: Motion, s: f32) -> f32 {
    -(1.0 - ease_back(age, 1.5 * motion.slide)) * TRAVEL * motion.slide_distance * s
}

/// The card a notice of `priority` and `category` is drawn on.
pub fn look(priority: Priority, category: NoticeCategory) -> Card {
    let card = |key, solid, z| Card { tab: TAB, key, solid, z };
    match priority {
        Priority::Critical => card(keys::CRITICAL, true, Z_CRITICAL),
        Priority::High => card(keys::CAUTION, false, Z),
        _ => card(category_key(category), false, Z),
    }
}

/// The colour of a category's tab.
fn category_key(category: NoticeCategory) -> &'static str {
    match category {
        NoticeCategory::Pursuit => keys::TEXT,
        NoticeCategory::Race | NoticeCategory::Driving => keys::ACCENT,
        NoticeCategory::Vehicle => keys::CAUTION,
        NoticeCategory::Career => keys::SUCCESS,
    }
}

/// Where an icon goes in the tab `tab` at HUD scale `s`.
pub fn icon_rect(tab: Rect, s: f32) -> Rect {
    let side = (ICON * s).min(0.7 * tab.h);
    Rect::new(tab.x, tab.y, side, side)
}

/// Adds every card shown.
pub fn draw(parts: &mut Parts<'_>, notices: &[NoticeView], frame: &HudBox, motion: Motion) {
    for (notice, rect) in notices.iter().zip(rects(notices, frame, parts.sizing())) {
        let fade = fade(notice, motion);
        if fade <= 0.0 {
            continue;
        }
        parts.fade_from(floor(notice.priority), fade);
        plate(parts, notice, Rect { x: rect.x + slide(notice.age, motion, frame.scale()), ..rect }, motion);
    }
}

/// One card: the tab with its icon, the title, the second line and the count badge.
fn plate(parts: &mut Parts<'_>, notice: &NoticeView, rect: Rect, motion: Motion) {
    let s = parts.scale();
    let card = look(notice.priority, notice.category);
    let faces = parts.card(rect, card);
    let ink = parts.colour(faces.icon, 1.0);
    parts.push(icon(notice.icon, icon_rect(faces.tab, s), ink, card.z));
    let text = faces.text;
    let split = text.min_y() + PAD * s + parts.sizing().units(TITLE_SIZE);
    let title = edges(text.min_x(), split - parts.sizing().units(TITLE_SIZE), text.max_x(), split);
    let mut room = title.w;
    if notice.count > 1 {
        let count = crate::i18n::t!("hud-notify-count", count = notice.count);
        let label =
            Label::numeric(count, size::NOTIFICATION_TITLE).colour(keys::TEXT_SECONDARY).justify(right()).z(card.z);
        room -= parts.width(&label) + 4.0 * s;
        parts.text(label, title);
    }
    let label = Label::display(notice.text.to_uppercase(), TITLE_SIZE).colour(keys::TEXT).justify(left()).z(card.z);
    let label = parts.fitted(label, room);
    parts.text(label, title);
    if let Some(secondary) = &notice.secondary {
        let top = split + LINE_GAP * s;
        let line = edges(text.min_x(), top, text.max_x(), top + parts.sizing().units(size::NOTIFICATION_LINE));
        let label = Label::label(secondary.clone(), size::NOTIFICATION_LINE).colour(keys::TEXT_SECONDARY);
        let label = parts.fitted(label.justify(left()).z(card.z), line.w);
        parts.text(label, line);
    }
    if notice.priority >= Priority::High && motion.pulse_moves {
        sheen(parts, rect, notice.age, card.z);
    }
}

/// The light that runs once over an urgent card as it comes in.
fn sheen(parts: &mut Parts<'_>, rect: Rect, age: f32, z: f32) {
    let t = ramp(age - 0.1, SHEEN_SECS);
    if t <= 0.0 || t >= 1.0 {
        return;
    }
    let width = 0.16 * rect.w;
    let x = rect.min_x() + width / 2.0 + (rect.w - 2.0 * width) * t;
    let light = parts.colour(keys::TEXT, 0.3 * (1.0 - t));
    let half = |x| Rect::new(x, rect.y, width / 2.0, rect.h);
    let shape = Shape::new().at_depth(z);
    parts.shape(shape.shaded(half(x), [clear(light), light]).shaded(half(x + width / 2.0), [light, clear(light)]));
}
