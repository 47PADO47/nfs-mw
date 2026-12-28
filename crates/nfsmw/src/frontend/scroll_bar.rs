//! The scroll bar of a menu list: a backing, a handle as tall as the window is of the list, and an arrow at each end.
//! The packages name the four objects `scrollbar_*`. The message screens' arrows have other names and dim by themselves.

use blackbox_feng::fe_hash_upper;

use super::logic::Cx;

const PARTS: [&str; 4] = ["scrollbar_Backing", "scrollbar_Handle", "scrollbar_Arrow_1", "scrollbar_Arrow_2"];

/// What the bar shows, in rows.
#[derive(Debug, Clone, Copy)]
pub(super) struct Span {
    /// The rows in the window and in the whole list.
    pub window: usize,
    pub rows: usize,
    /// The window's first row.
    pub first: usize,
    /// The row with the highlight: at an end of the list, that end's arrow is dim.
    pub selected: usize,
}

/// The handle's height and the distance of its top from the backing's, for a backing `track` tall.
fn handle(span: Span, track: f32) -> (f32, f32) {
    let height = track * span.window as f32 / span.rows as f32;
    let travel = (track - height) / (span.rows - span.window) as f32;
    (height, span.first as f32 * travel)
}

/// Puts the handle at `span`, or hides the bar when the whole list fits the window. The arrows stay as they are, for a list
/// without a highlighted row. Whether the bar is shown.
pub(super) fn place(cx: &mut Cx, span: Span) -> bool {
    let shown = span.rows > span.window;
    for object in PARTS.map(|name| cx.named(name)).into_iter().flatten() {
        cx.rt.set_hidden(object, !shown);
    }
    if !shown {
        return false;
    }
    let (Some(backing), Some(bar)) = (cx.named(PARTS[0]), cx.named(PARTS[1])) else { return false };
    let (Some(at), Some(size), Some(width)) = (cx.rt.position(backing), cx.rt.size(backing), cx.rt.size(bar)) else {
        return false;
    };
    let (height, from_top) = handle(span, size.y);
    cx.rt.set_size_xy(bar, width.x, height);
    cx.rt.set_position_xy(bar, at.x, at.y - size.y * 0.5 + from_top + height * 0.5);
    true
}

/// Puts the bar at `span` and dims the arrow at the end of the list the highlight is on.
pub(super) fn refresh(cx: &mut Cx, span: Span) {
    if !place(cx, span) {
        return;
    }
    for (name, dim) in [(PARTS[2], span.selected == 0), (PARTS[3], span.selected + 1 == span.rows)] {
        let Some(object) = cx.named(name) else { continue };
        let script = fe_hash_upper(match dim {
            true => "DIM",
            false => "NORMAL",
        });
        if cx.rt.script_of(object) != Some(script) {
            cx.rt.run_script(object, script);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_handle_is_the_windows_share_of_the_track_and_ends_at_its_foot() {
        let at = |first| handle(Span { window: 6, rows: 61, first, selected: first }, 140.0);
        let (height, top) = at(0);
        assert!((height - 13.77).abs() < 0.01, "{height}");
        assert_eq!(top, 0.0);
        let (height, top) = at(55);
        assert!((top + height - 140.0).abs() < 1e-3);
    }
}
