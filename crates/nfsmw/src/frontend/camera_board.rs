//! The camera's walk to the Blacklist on the safe house's wall: from the menu's pose along the car to the board, and back.
//! [ours]
//!
//! While the Blacklist is the highlighted row the camera goes to the board, after a short wait so that a quick scroll past
//! the row moves nothing. The walk is a spring from 0 (the menu's pose) to 1 (the board's), so it can turn round at any
//! moment without a jolt. The way between runs past the car's side and turns in to the wall once it is clear of the nose.

use blackbox_gfx::LocalLight;
use glam::{Mat3, Vec3};

use super::camera_pose::CameraPose;
use super::stage::Stage;

/// Seconds the row is highlighted before the camera leaves, and how stiff the spring is: about 1.2 s there. [ours]
const WAIT: f32 = 0.22;
const PULL: f32 = 5.2;

/// The board in the room's own frame, metres (the stage file's quad): the wall it is on, the middle of the writing and
/// the writing's width and height.
const WALL_X: f32 = 12.65;
const MIDDLE: [f32; 2] = [0.10, 1.32];
const WRITING: [f32; 2] = [2.86, 2.36];
/// The eye's height, and where the way there bends: beside the car's nose, clear of the widest body kits.
const EYE_HEIGHT: f32 = 1.36;
const BEND: Vec3 = Vec3::new(4.0, -2.6, 1.0);
/// The field of view and the roll at the board, degrees.
const FOV: f32 = 50.0;
const ROLL: f32 = 2.0;
/// How far the eye may go back for a narrow window, metres.
const FARTHEST: f32 = 6.5;
/// The menu takes this much of the picture's width beside the board, in the interface's units (480 to the height), and
/// the writing ends at this share of the width.
const MENU_WIDTH: f32 = 335.0;
const RIGHT: f32 = 0.97;
/// The share of the picture's height the writing may take, and the share of the way aside the eye steps: the rest it turns.
const TALL: f32 = 0.92;
const STEP_ASIDE: f32 = 0.6;
/// How near the picture's top and bottom the writing may come, as a share of half the height.
const EDGE: f32 = 0.97;

/// The lamp over the board: where it hangs in the room's frame, how far it reaches (metres), the edges of its cone
/// (degrees from its middle) and its colour, a warm bulb.
const LAMP: Vec3 = Vec3::new(WALL_X - 2.4, MIDDLE[0], 2.9);
const LAMP_REACH: f32 = 7.0;
const LAMP_CONE: (f32, f32) = (20.0, 50.0);
const LAMP_COLOUR: Vec3 = Vec3::new(1.7, 1.48, 1.15);
/// The part of the way over which the lamp comes up.
const LAMP_UP: (f32, f32) = (0.25, 0.85);

/// Where the camera is on its way to the board.
#[derive(Clone, Copy, Debug, Default)]
pub(super) struct BoardWalk {
    wanted: bool,
    /// Seconds the board has been wanted.
    waited: f32,
    /// How far along the way, 0 to 1, and how fast.
    at: f32,
    speed: f32,
}

impl BoardWalk {
    /// Whether the camera should be at the board. `at_once` puts it there without the walk.
    pub fn want(&mut self, wanted: bool, at_once: bool) {
        if wanted != self.wanted {
            (self.wanted, self.waited) = (wanted, 0.0);
        }
        if at_once {
            (self.at, self.speed) = (f32::from(u8::from(wanted)), 0.0);
        }
    }

    /// Lets `dt` seconds go by: a critically damped spring, exact for any step.
    pub fn advance(&mut self, dt: f32) {
        if self.wanted {
            self.waited += dt;
        }
        let goal = f32::from(u8::from(self.wanted && self.waited >= WAIT));
        let off = self.at - goal;
        let push = self.speed + PULL * off;
        let fade = (-PULL * dt).exp();
        (self.at, self.speed) = (goal + (off + push * dt) * fade, (self.speed - PULL * push * dt) * fade);
        if (self.at - goal).abs() < 1e-4 && self.speed.abs() < 1e-3 {
            (self.at, self.speed) = (goal, 0.0);
        }
    }

    /// The light over the board, which comes up while the camera walks there; `None` at the menu's pose. The room is
    /// too dark to read a wall in.
    pub fn lamp(&self) -> Option<LocalLight> {
        let part = ((self.at - LAMP_UP.0) / (LAMP_UP.1 - LAMP_UP.0)).clamp(0.0, 1.0);
        let level = part * part * (3.0 - 2.0 * part);
        if level <= 0.0 {
            return None;
        }
        let at = room_to_stage(LAMP);
        let ahead = (room_to_stage(Vec3::new(WALL_X, MIDDLE[0], MIDDLE[1])) - at).normalize();
        Some(LocalLight {
            position: at.to_array(),
            range: LAMP_REACH,
            direction: ahead.to_array(),
            outer_cos: LAMP_CONE.1.to_radians().cos(),
            color: (LAMP_COLOUR * level).to_array(),
            inner_cos: LAMP_CONE.0.to_radians().cos(),
            upper_plane: None,
            casts_shadow: false,
            shadow_exclude: None,
        })
    }

    /// The camera for a window of `aspect`, on the way from the menu's `pose`.
    pub fn pose(&self, pose: CameraPose, aspect: f32) -> CameraPose {
        let t = self.at.clamp(0.0, 1.0);
        if t == 0.0 {
            return pose;
        }
        let board = board_pose(aspect);
        let mix = |from: f32, to: f32| from + (to - from) * t;
        let bend = room_to_stage(BEND);
        let (start, end) = (pose.eye(), board.eye());
        let eye = start * (1.0 - t) * (1.0 - t) + bend * 2.0 * t * (1.0 - t) + end * t * t;
        let roll = mix(short_turn(pose.roll), board.roll);
        CameraPose::looking(eye, pose.target.lerp(board.target, t), roll, mix(pose.fov, board.fov))
    }
}

/// The pose that has the whole list beside the menu in a window of `aspect`.
fn board_pose(aspect: f32) -> CameraPose {
    let tall = (CameraPose::looking(Vec3::X, Vec3::ZERO, 0.0, FOV).fov_y().to_radians() / 2.0).tan();
    let wide = tall * aspect;
    let left = (MENU_WIDTH / (480.0 * aspect)).min(0.6);
    let whole = (WRITING[0] / ((RIGHT - left) * 2.0 * wide)).max(WRITING[1] / (TALL * 2.0 * tall));
    // Where the middle of the writing goes, from the middle of the picture, as a share of half its width.
    let aside = (left + RIGHT - 1.0) * wide;
    // Seen from aside the writing's near end is taller than its middle, so the eye backs off until that fits too.
    let mut distance = whole.min(FARTHEST);
    while distance < FARTHEST && !stands_whole(pose_at(distance, aside), aspect) {
        distance *= 1.03;
    }
    pose_at(distance, aside)
}

/// Whether the writing's corners are inside the picture's top and bottom.
fn stands_whole(pose: CameraPose, aspect: f32) -> bool {
    let tall = (pose.fov_y().to_radians() / 2.0).tan();
    let view = pose.lens(aspect).view;
    [(1.0, 1.0), (1.0, -1.0), (-1.0, 1.0), (-1.0, -1.0)].into_iter().all(|(side, up)| {
        let corner = Vec3::new(WALL_X, MIDDLE[0] + side * WRITING[0] / 2.0, MIDDLE[1] + up * WRITING[1] / 2.0);
        let at = view * room_to_stage(corner).extend(1.0);
        (at.y / (at.z * tall)).abs() < EDGE
    })
}

/// The pose `distance` from the wall with the middle of the writing `aside` of the middle of the picture (a tangent).
fn pose_at(distance: f32, aside: f32) -> CameraPose {
    let middle = Vec3::new(WALL_X, MIDDLE[0], MIDDLE[1]);
    let eye = Vec3::new(WALL_X - distance, MIDDLE[0] + STEP_ASIDE * aside * distance, EYE_HEIGHT);
    let ahead = Mat3::from_rotation_z(aside.atan()) * (middle - eye);
    CameraPose::looking(room_to_stage(eye), room_to_stage(eye + ahead), ROLL, FOV)
}

/// A place in the room's own frame, in the frame of the stage and the camera.
fn room_to_stage(at: Vec3) -> Vec3 {
    Mat3::from_rotation_z(Stage::SafeHouse.room_yaw().to_radians()) * at
}

/// An angle in degrees brought into -180..=180.
fn short_turn(angle: f32) -> f32 {
    (angle + 180.0).rem_euclid(360.0) - 180.0
}

#[cfg(test)]
#[path = "camera_board_tests.rs"]
mod tests;
