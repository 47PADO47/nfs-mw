//! The milestones a chase counts for, as one line under the pursuit panel: the bin's own icons, the done ones dimmed, and
//! how far the one in the light is, as `value/goal`. The original's milestone board shows the same
//! (`hud/milestone_board.rs`); like there the line moves on to the next open milestone every few seconds.

use blackbox_ui::{Component, DEFAULT_Z, Image, LayoutCx, Rect, Skin};

use super::super::parts::{Parts, right};
use super::super::text::Label;
use super::super::tokens::keys;
use crate::hud::{BoardSlot, MILESTONE_SLOTS, MilestoneBoard, milestone_progress};

/// The line's height at scale 1, an icon's side, the distance between two, the room at the ends, and the figures.
pub const HEIGHT: f32 = 18.0;
const ICON: f32 = 13.0;
const PITCH: f32 = 17.0;
const PAD: f32 = 10.0;
const FIGURE: f32 = 11.5;
/// How strongly an icon stands: done, open, and the one the figures are of.
const DONE: f32 = 0.28;
const OPEN: f32 = 0.7;
const LIT: f32 = 1.0;
/// Seconds the figures stay with one milestone.
const EACH: f32 = 3.0;

/// The slot whose figures show at `now`; `None` once every milestone is done.
pub fn lit(slots: &[BoardSlot], now: f32) -> Option<usize> {
    let open: Vec<usize> = (0..slots.len()).filter(|&i| !slots[i].done).collect();
    let turn = (now.max(0.0) / EACH) as usize;
    open.get(turn.checked_rem(open.len())?).copied()
}

/// Draws the line in `row`. Returns whether there was anything to draw.
pub fn draw(parts: &mut Parts<'_>, row: Rect, board: &MilestoneBoard, now: f32) -> bool {
    let slots = &board.slots[..board.slots.len().min(MILESTONE_SLOTS)];
    if slots.is_empty() {
        return false;
    }
    let s = parts.scale();
    parts.panel(row);
    let lit = lit(slots, now);
    let side = ICON * s;
    for (i, slot) in slots.iter().enumerate().filter(|(_, slot)| slot.icon != 0) {
        let share = match (slot.done, lit == Some(i)) {
            (true, _) => DONE,
            (false, true) => LIT,
            (false, false) => OPEN,
        };
        let mut icon = Image::raw(slot.icon).with_tint(parts.colour(keys::TEXT, share)).with_z(DEFAULT_Z);
        let x = row.min_x() + (PAD + PITCH * i as f32) * s + side / 2.0;
        icon.layout(&LayoutCx::new(&Skin::new(), now), Rect::new(x, row.y, side, side));
        parts.push(icon);
    }
    if let Some(slot) = lit.and_then(|i| slots.get(i)) {
        let figure = Label::stencil(milestone_progress(slot), FIGURE).justify(right());
        let room = row.w - (2.0 * PAD + PITCH * slots.len() as f32) * s;
        let figure = parts.fitted(figure, room);
        parts.text(figure, Rect { w: row.w - 2.0 * PAD * s, ..row });
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::MilestoneDisplay;

    fn slot(done: bool) -> BoardSlot {
        BoardSlot { icon: 1, display: MilestoneDisplay::Number, value: 3.0, goal: 10.0, done }
    }

    #[test]
    fn the_figures_go_round_the_open_milestones() {
        let slots = [slot(false), slot(true), slot(false)];
        assert_eq!([0.0, 2.9, 3.0, 6.1].map(|now| lit(&slots, now)), [Some(0), Some(0), Some(2), Some(0)]);
        assert_eq!(lit(&[slot(true)], 0.0), None);
        assert_eq!(lit(&[], 0.0), None);
    }
}
