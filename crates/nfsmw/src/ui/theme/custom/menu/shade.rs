//! The dark a page stands on, from page to page (`docs/specs/custom-hud/menus.md` section 2.1).
//!
//! A page's words go and come, but the dark under them is one thing: it fades in over the scene with the first page,
//! goes over to the shape the next page wants, and fades out with the last. It has no title to be told apart by, so
//! where each kind of it was last is kept here, beside the menus' clocks.
//!
//! The nodes of a shade carry the name of its [`Kind`]. A page that leaves keeps its shade only while no page that is
//! still up has one of the same kind (`frontend/screens/leaving.rs`).

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use blackbox_ui::SlotId;

use super::Parts;
use crate::ui::theme::custom::shape::ease_out;

/// How long a shade takes to come in or to reach its next shape, in seconds.
const SHADE_SECS: f32 = 0.18;
/// A shade not drawn for this long, in seconds, is gone.
const GAP: f32 = 0.10;
/// The names of the shades' nodes start here.
const NAMES: u32 = 0xE0C1_0000;

/// The shades there are, by where they are dark.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Kind {
    /// The side a list is on.
    List,
    /// The corners round a car in the garage.
    Garage,
    /// The head and the foot of a car select.
    Showroom,
    /// Everything behind a question.
    Dialog,
    /// The game behind a race that is offered on the road.
    Event,
}

impl Kind {
    /// The name its nodes carry.
    pub(super) const fn name(self) -> u32 {
        NAMES + 1 + self as u32
    }
}

/// The names of the nodes of the shades, one for each kind.
pub const SHADES: [u32; 5] =
    [Kind::List.name(), Kind::Garage.name(), Kind::Showroom.name(), Kind::Dialog.name(), Kind::Event.name()];

/// A shade as it is drawn: its strength, 0 to 1, and the four numbers that shape it.
pub(super) type Shade = [f32; 5];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Track {
    from: Shade,
    to: Shade,
    since: f32,
    now: Shade,
    seen: f32,
}

/// Where the shades are, by slot and kind. Clones share one map.
#[derive(Clone, Debug, Default)]
pub struct ShadeCell {
    tracks: Arc<Mutex<HashMap<(SlotId, Kind), Track>>>,
}

impl ShadeCell {
    /// The shade of `kind` under the page on `slot` at `time`, on its way to `shape`.
    fn of(&self, (slot, kind): (SlotId, Kind), [a, b, c, d]: [f32; 4], time: f32) -> Shade {
        let mut tracks = self.tracks.lock().unwrap_or_else(PoisonError::into_inner);
        tracks.retain(|_, track| (0.0..=GAP).contains(&(time - track.seen)));
        let to = [1.0, a, b, c, d];
        let start = |from| Track { from, to, since: time, now: from, seen: time };
        let track = match tracks.get(&(slot, kind)) {
            Some(track) if track.to == to => *track,
            Some(track) => start(track.now),
            // The page before had one: this one goes on from it.
            None => {
                let last = tracks
                    .iter()
                    .filter(|((_, had), _)| *had == kind)
                    .max_by(|(_, x), (_, y)| x.seen.total_cmp(&y.seen));
                start(last.map_or([0.0, a, b, c, d], |(_, track)| track.now))
            }
        };
        let along = ease_out(time - track.since, SHADE_SECS);
        let now = std::array::from_fn(|i| track.from[i] + (track.to[i] - track.from[i]) * along);
        tracks.insert((slot, kind), Track { now, seen: time, ..track });
        now
    }
}

impl Parts<'_, '_> {
    /// The shade of `kind` that this page wants in `shape`, where it is now. At rest when nothing moves.
    pub(super) fn shade(&self, kind: Kind, shape: [f32; 4]) -> Shade {
        let [a, b, c, d] = shape;
        match &self.words {
            Some((glides, slot)) => glides.shades.of((*slot, kind), shape, self.cx.time_s),
            None => [1.0, a, b, c, d],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MAIN: SlotId = SlotId::new(20);
    const PAGE: SlotId = SlotId::new(23);
    const NARROW: [f32; 4] = [0.0, 0.8, 100.0, 200.0];
    const WIDE: [f32; 4] = [0.0, 0.6, 300.0, 400.0];

    #[test]
    fn the_first_page_brings_the_dark_and_the_next_one_goes_on_from_it() {
        let cell = ShadeCell::default();
        assert_eq!(
            cell.of((MAIN, Kind::List), NARROW, 1.0),
            [0.0, 0.0, 0.8, 100.0, 200.0],
            "in its shape, from nothing"
        );
        let half = cell.of((MAIN, Kind::List), NARROW, 1.05)[0];
        assert!(half > 0.3 && half < 1.0);
        cell.of((MAIN, Kind::List), NARROW, 1.12);
        assert_eq!(cell.of((MAIN, Kind::List), NARROW, 1.2)[0], 1.0, "it stands");
        let next = cell.of((PAGE, Kind::List), WIDE, 1.21);
        assert_eq!((next[0], next[3]), (1.0, 100.0), "no gap, and it leaves from the last page's edge");
        let there = cell.of((PAGE, Kind::List), WIDE, 1.29);
        assert!(there[3] > 200.0);
    }

    #[test]
    fn another_kind_or_a_closed_menu_starts_from_nothing() {
        let cell = ShadeCell::default();
        cell.of((MAIN, Kind::List), NARROW, 1.0);
        assert_eq!(cell.of((PAGE, Kind::Garage), NARROW, 1.01)[0], 0.0);
        cell.of((MAIN, Kind::List), NARROW, 1.09);
        assert_eq!(cell.of((MAIN, Kind::List), NARROW, 1.5)[0], 0.0, "it was closed for a while");
    }
}
