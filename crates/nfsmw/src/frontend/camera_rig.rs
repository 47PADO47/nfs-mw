//! The front end's camera, shared by the backdrops the menus swap between (spec: `docs/specs/menu-backdrop-looks.md`
//! section 4.4). The original has one camera mover that outlives every screen: it plays an intro when a stage comes up and
//! then eases to the pose of each screen that opens, or that is backed out to. A `MenuScene` is rebuilt when the look
//! changes (the main menu to the career menu), so the mover lives here and both ends hold a handle to it.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use game_install::GameDir;
use glam::Mat3;
use nfsmw_data::frontend_camera::PoseBook;

use super::camera_board::BoardWalk;
use super::camera_move::CameraMove;
use super::camera_pose::CameraPose;
use super::stage::Stage;

/// Seconds that end any intro.
const INTRO_OVER: f32 = 1.0e6;
/// How far the camera turns away from the side a list menu is on, degrees, so the car stands clear of the list, and how
/// long it takes to get most of the way there, seconds. [ours]
const ROOM_DEGREES: f32 = 7.5;
const ROOM_SECS: f32 = 0.35;

#[derive(Default)]
struct State {
    /// The install's poses, read when the first intro starts.
    book: Option<PoseBook>,
    /// The stage whose intro the camera played last; another stage plays its own.
    stage: Option<Stage>,
    motion: Option<CameraMove>,
    /// The intro has just started: the first screen's pose is only noted, as the original does while its intro flag is
    /// set, so the screen does not cut the intro short.
    fresh: bool,
    /// The pose collection of the screen the camera last went to.
    shown: Option<&'static str>,
    /// An intro starts at its end (`CameraRig::settled`).
    settled: bool,
    /// The screen that came up with the stage intro takes its own pose after that intro completes.
    deferred: Option<&'static str>,
    /// Whether a list at the left wants room, and how much of it the camera has made, 0 to 1.
    wants_room: bool,
    room: f32,
    /// The walk to the board on the safe house's wall, and whether that board shows the career's own list.
    walk: BoardWalk,
    own_board: bool,
    /// The board is still being chalked: the camera does not set out for it yet.
    board_held: bool,
}

/// A handle on the camera. Clones share one camera.
#[derive(Clone, Default)]
pub struct CameraRig(Arc<Mutex<State>>);

#[cfg(test)]
#[path = "camera_rig_tests.rs"]
mod tests;

impl CameraRig {
    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// A camera whose intros are over as they begin, for a picture of the screen at rest (`view-screen --screenshot`).
    pub fn settled() -> Self {
        let rig = Self::default();
        rig.state().settled = true;
        rig
    }

    /// Forgets where the camera was, so the next stage plays its intro even when it is the one played last.
    pub fn reset(&self) {
        let mut state = self.state();
        (state.stage, state.motion, state.shown) = (None, None, None);
        state.deferred = None;
    }

    /// A backdrop of `stage` is up. A stage that did not have the camera before plays its intro: the camera is put on
    /// `angle_entry_<intro>` and eases onto `angle_final_<intro>`. One that had it keeps its camera. An install whose poses
    /// cannot be read leaves the camera empty, and the backdrop uses its own.
    pub fn begin(&self, dir: &GameDir, stage: Stage, intro: &str) {
        let mut state = self.state();
        if state.stage == Some(stage) {
            return;
        }
        if state.book.is_none() {
            state.book = PoseBook::load(dir).inspect_err(|e| log::warn!("the menu camera has no poses: {e:#}")).ok();
        }
        let Some(book) = &state.book else { return };
        let (entry, goal) = (book.angle(&format!("angle_entry_{intro}")), book.angle(&format!("angle_final_{intro}")));
        let (Some(entry), Some(goal)) = (entry, goal) else {
            return log::warn!("the menu camera has no intro poses for {intro}");
        };
        let mut motion = CameraMove::between(&entry, &goal);
        if state.settled {
            motion.advance(INTRO_OVER);
        }
        state.motion = Some(motion);
        (state.stage, state.fresh, state.shown) = (Some(stage), true, None);
        state.deferred = None;
    }

    /// A retained garage returns to another room without replaying that room's entry sequence.
    /// The next `show` starts its normal screen transition from the current pose.
    pub(super) fn resume_stage(&self, stage: Stage) -> bool {
        let mut state = self.state();
        if state.book.is_none() || state.motion.is_none() {
            return false;
        }
        state.stage = Some(stage);
        state.fresh = false;
        state.shown = None;
        state.deferred = None;
        true
    }

    /// The screen on top has the pose collection `screen`: the camera eases to its pose from where it is. Asking again for
    /// the same collection does nothing.
    pub fn show(&self, screen: &'static str) {
        let mut state = self.state();
        if state.shown == Some(screen) || state.motion.is_none() {
            return;
        }
        state.shown = Some(screen);
        // Only the screen that comes up with the intro waits: the original clears its intro flag as the intro starts, so
        // a later screen with another pose starts its move at once, from wherever the intro has got to.
        let first = std::mem::take(&mut state.fresh);
        if first && !state.settled {
            state.deferred = Some(screen);
            return;
        }
        state.deferred = None;
        let Some(goal) = state.book.as_ref().and_then(|book| book.screen(screen)) else { return };
        let settle = first && state.settled;
        if let Some(motion) = &mut state.motion {
            motion.retarget(&goal);
            // A direct screenshot of a submenu needs that screen's rest pose, not the stage intro's final pose.
            if settle {
                motion.advance(INTRO_OVER);
            }
        }
    }

    /// Resume the selected screen's authored move from the player's inspection pose.
    pub(super) fn resume_from(&self, pose: CameraPose) -> bool {
        let mut state = self.state();
        let Some(goal) = state.shown.and_then(|screen| state.book.as_ref()?.screen(screen)) else { return false };
        state.motion = Some(CameraMove::from_pose(pose, &goal));
        true
    }

    /// Inspection belongs to a screen's Bool policy, not to every screen sharing the garage room.
    pub(super) fn user_rotate(&self) -> bool {
        let state = self.state();
        state
            .shown
            .and_then(|screen| state.book.as_ref().map(|book| book.screen_options(screen).user_rotate))
            .unwrap_or(false)
    }

    pub(super) fn moving(&self) -> bool {
        self.state().motion.as_ref().is_some_and(|motion| !motion.finished())
    }

    /// The selected angle also supplies the damping and periods of the transition into inspection.
    pub(super) fn screen_angle(&self) -> Option<nfsmw_data::frontend_camera::CameraAngle> {
        let state = self.state();
        state.shown.and_then(|screen| state.book.as_ref()?.screen(screen))
    }

    /// Whether a list menu covers the left of the picture: the camera turns a little aside, which moves the car to the right.
    pub(super) fn make_room(&self, wanted: bool) {
        let mut state = self.state();
        state.wants_room = wanted;
        if state.settled {
            state.room = f32::from(u8::from(wanted));
        }
    }

    /// Whether the safe house's board shows the career's own list, and whether the camera stands in front of it.
    pub(super) fn face_board(&self, own_board: bool, wanted: bool) {
        let mut state = self.state();
        state.own_board = own_board;
        let at_once = state.settled;
        let there = !state.board_held;
        state.walk.want(own_board && wanted && there, at_once);
    }

    /// Keeps the camera from the board while its list is not on it yet.
    pub(super) fn hold_board(&self, held: bool) {
        self.state().board_held = held;
    }

    /// Whether the board shows the career's own list ([`Self::face_board`]).
    pub(super) fn own_board(&self) -> bool {
        self.state().own_board
    }

    /// The light over the board while the camera is there or on its way.
    pub(super) fn board_lamp(&self) -> Option<blackbox_gfx::LocalLight> {
        self.state().walk.lamp()
    }

    /// Lets `dt` seconds go by. Whether the camera has a pose to show.
    pub fn advance(&self, dt: f32) -> bool {
        let mut state = self.state();
        let goal = f32::from(u8::from(state.wants_room));
        state.room += (goal - state.room) * (1.0 - (-dt / ROOM_SECS).exp());
        state.walk.advance(dt);
        let Some(motion) = &mut state.motion else { return false };
        motion.advance(dt);
        if motion.finished() {
            let goal = state.deferred.take().and_then(|screen| state.book.as_ref()?.screen(screen));
            if let Some(goal) = goal
                && let Some(motion) = &mut state.motion
            {
                motion.retarget(&goal);
            }
        }
        true
    }

    /// Where the camera is, or `None` when no stage has given it a pose.
    pub fn pose(&self) -> Option<CameraPose> {
        let state = self.state();
        let pose = state.motion.as_ref().map(CameraMove::pose)?;
        Some(aside(pose, ROOM_DEGREES * state.room))
    }

    /// Where the camera is in a window of `aspect`: on its way to the board as well ([`Self::face_board`]).
    pub(super) fn pose_in(&self, aspect: f32) -> Option<CameraPose> {
        let pose = self.pose()?;
        Some(self.state().walk.pose(pose, aspect))
    }
}

/// `pose` looking `degrees` further to the left from the same place.
fn aside(pose: CameraPose, degrees: f32) -> CameraPose {
    if degrees == 0.0 {
        return pose;
    }
    let eye = pose.eye();
    let target = eye + Mat3::from_rotation_z(degrees.to_radians()) * (pose.target - eye);
    CameraPose { target, ..pose }
}
