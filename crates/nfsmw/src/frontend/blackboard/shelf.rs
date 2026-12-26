//! The board drawn before it is looked at. Its picture takes a moment to draw, and a wall that changes while the player
//! stands in front of it gives the trick away, so the list is chalked up as soon as the career's standing is known: in the
//! career's menus, or on the road after a race that changed it. The finished picture waits here for the safe house.
//! Spec: `docs/specs/custom-hud/safehouse-board.md`, section 2.

use std::sync::{Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use bevy_ecs::prelude::*;
use bevy_time::Time;
use game_install::GameDir;

use super::{Drawn, Line, draw};
use crate::frontend::career_screens::blacklist::board_lines;
use crate::frontend::flow::Frontend;
use crate::frontend::room::RoomData;
use crate::frontend::stage::Stage;
use crate::settings::{Settings, UiStyle};

/// How often the career's standing is looked at.
const LOOK_EVERY: Duration = Duration::from_secs(1);

type Worker = JoinHandle<Option<Drawn>>;

/// What has been drawn, or is being drawn, for the wall.
#[derive(Default)]
struct Shelf {
    /// The list on the wall of the room that is up or parked.
    hung: Option<Vec<Line>>,
    ahead: Option<(Vec<Line>, Worker)>,
}

/// What the shelf has for a list.
pub(super) enum Found {
    /// Nobody draws it.
    Nothing,
    Drawing,
    /// It is done; `None` when the wall could not be read.
    Done(Option<Drawn>),
}

impl Shelf {
    fn needs(&self, lines: &[Line]) -> bool {
        let there = |list: &Vec<Line>| list == lines;
        !self.hung.as_ref().is_some_and(there) && !self.ahead.as_ref().is_some_and(|(list, _)| there(list))
    }

    fn take(&mut self, lines: &[Line]) -> Found {
        match self.ahead.take_if(|(list, worker)| list == lines && worker.is_finished()) {
            Some((_, worker)) => Found::Done(worker.join().ok().flatten()),
            None if self.ahead.as_ref().is_some_and(|(list, _)| list == lines) => Found::Drawing,
            None => Found::Nothing,
        }
    }
}

fn shelf() -> MutexGuard<'static, Shelf> {
    static SHELF: Mutex<Shelf> = Mutex::new(Shelf { hung: None, ahead: None });
    SHELF.lock().unwrap_or_else(PoisonError::into_inner)
}

/// What there is for `lines`. A finished picture is handed over.
pub(super) fn take(lines: &[Line]) -> Found {
    shelf().take(lines)
}

/// The wall has `lines` on it now, or the game's own picture again.
pub(super) fn hung(lines: Option<Vec<Line>>) {
    shelf().hung = lines;
}

/// Draws the board with `lines` on a worker, unless it is on the wall or on the shelf already.
pub(super) fn prepare(dir: &GameDir, lines: Vec<Line>) {
    let mut shelf = shelf();
    if !shelf.needs(&lines) {
        return;
    }
    let (dir, list) = (dir.clone(), lines.clone());
    let worker = std::thread::Builder::new().name("blackboard".to_owned()).spawn(move || {
        let room = RoomData::read(&dir, Stage::SafeHouse);
        room.inspect_err(|e| log::warn!("the safe house's board is not drawn: {e:#}"))
            .ok()
            .and_then(|r| draw(&r, &list))
    });
    match worker {
        Ok(worker) => shelf.ahead = Some((lines, worker)),
        Err(e) => log::warn!("the safe house's board is not drawn: {e}"),
    }
}

/// Has the board ready for the safe house, in the menus and on the road, while the look that shows it is on.
pub fn look_ahead(
    frontend: Res<Frontend>,
    settings: Res<Settings>,
    time: Res<Time<bevy_time::Real>>,
    mut next: Local<Duration>,
) {
    if settings.ui_style != UiStyle::Custom || time.elapsed() < *next {
        return;
    }
    *next = time.elapsed() + LOOK_EVERY;
    if let Some(lines) = board_lines() {
        prepare(&frontend.dir, lines);
    }
}

#[cfg(test)]
mod tests {
    use super::super::State;
    use super::*;

    fn list(state: State) -> Vec<Line> {
        vec![Line { rank: 15, text: "Ho Seun \"SONNY\"".to_owned(), state }]
    }

    fn wait(shelf: &mut Shelf, lines: &[Line]) -> Option<Drawn> {
        loop {
            match shelf.take(lines) {
                Found::Done(drawn) => return drawn,
                Found::Drawing => std::thread::yield_now(),
                Found::Nothing => panic!("it was being drawn"),
            }
        }
    }

    #[test]
    fn a_board_is_drawn_once_and_handed_over_once() {
        let mut shelf = Shelf::default();
        let (now, won) = (list(State::Next), list(State::Beaten));
        assert!(shelf.needs(&now) && matches!(shelf.take(&now), Found::Nothing));
        shelf.ahead = Some((now.clone(), std::thread::spawn(|| Some(Drawn(vec![vec![0; 4]])))));
        assert!(!shelf.needs(&now), "it is on its way");
        assert!(shelf.needs(&won) && matches!(shelf.take(&won), Found::Nothing), "another standing is another board");
        assert!(wait(&mut shelf, &now).is_some());
        assert!(matches!(shelf.take(&now), Found::Nothing));
        shelf.hung = Some(now.clone());
        assert!(!shelf.needs(&now) && shelf.needs(&won), "only a new standing is drawn again");
    }
}
