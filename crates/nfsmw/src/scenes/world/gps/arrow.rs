//! The GPS arrow's placement and motion. The mesh is the game's own `MARKER_DIRECTION_AID` (see `gps/mod.rs`).
//!
//! The model is stored in physics axes (x right, y up, z forward). Measured on the installed model
//! (`GLOBAL/InGameA.bun`, 256 vertices): it is thin along y (0.31 m), symmetric across x (-1.11 to 1.11 m), and runs along
//! z from its point at -1.78 m (0.14 m wide), through the head's base (2.2 m wide), to the end of its shaft at 1.24 m
//! (0.85 m wide). So its face is the x-z plane and its point runs along -z (`docs/specs/gps-route.md`). It lies flat, face
//! up, with its point along the route.

use std::f32::consts::{PI, TAU};

use blackbox_roads::GpsState;
use glam::{Mat3, Mat4, Quat, Vec2, Vec3};

use crate::viewer::camera::Lens;

/// The arrow's size, as a share of the model's.
const SCALE: f32 = 0.2;
/// How much of its size the arrow grows and shrinks by while it pulses.
const PULSE: f32 = 0.1;
/// Pulses a second while searching: on the route, and at the largest deviation from it.
const PULSE_RATE: [f32; 2] = [1.5, 3.5];
/// How fast a pulse runs back to its start once the route is found again, pulses a second.
const PULSE_SETTLE: f32 = 1.5;
/// Turns a second: the least, and with the arrow pointing the wrong way.
const TURN_RATE: [f32; 2] = [0.125, 1.0];
/// How much farther away the arrow lies when the rear-view mirror takes the top of the picture.
const MIRROR_DISTANCE: f32 = 1.5;
/// The width of the picture the original's field of view is measured over, for a height of 1.
const ORIGINAL_ASPECT: f32 = 4.0 / 3.0;

/// The model's point, in the model's own axes.
pub const MODEL_POINT: Vec3 = Vec3::NEG_Z;

/// The model's axes in the world's frame (x forward, y left, z up): model -z (the point) is forward, model y (the thin
/// axis) is up, and model x is right. A rotation, so the face keeps its side.
const MODEL_TO_FLAT: Mat3 = Mat3::from_cols(Vec3::NEG_Y, Vec3::Z, Vec3::NEG_X);

/// What shares the screen with the picture the arrow is drawn in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picture {
    /// Nothing.
    Whole,
    /// The rear-view mirror, at the top.
    WithMirror,
    /// The other player's picture.
    Split,
}

/// Where the arrow lies: straight ahead of the camera, a quarter of the way from the middle of the picture up its field of
/// view, at the distance that keeps its size on screen about the same whatever the field of view.
pub fn place(lens: &Lens, picture: Picture, native_angle: Option<f32>) -> Vec3 {
    // The original uses the camera's unsigned full-turn angle. Widescreen scaling
    // changes the optical vertical field of view independently of that angle.
    let whole = match native_angle {
        Some(units) => f32::from((units as u16) >> 1) * (TAU / 65536.0),
        None => ((lens.fov_y_degrees.to_radians() * 0.5).tan() * ORIGINAL_ASPECT).atan(),
    };
    let half = match picture {
        Picture::Split => whole * 0.5,
        Picture::Whole | Picture::WithMirror => whole,
    };
    let distance = match picture {
        Picture::WithMirror => MIRROR_DISTANCE,
        Picture::Whole | Picture::Split => 1.0,
    };
    let reach = 2.0 * half.cos();
    let (rise, ahead) = (half * 0.5).sin_cos();
    lens.view.inverse().transform_point3(Vec3::new(0.0, rise * reach, -ahead * reach * distance))
}

/// The arrow's turn and pulse. They run in real time, from one drawn frame to the next.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Motion {
    /// The way the arrow points, radians about up from the world's x; `None` until it is drawn for the first time.
    pub yaw: Option<f32>,
    /// How far through a pulse it is, 0 to 1.
    pulse: f32,
    eye: Option<Vec3>,
}

impl Motion {
    /// Camera metres per second. Repeated draws of a frozen frame do not advance the sample.
    pub fn camera_speed(&mut self, eye: Vec3, dt: f32, initial: f32) -> f32 {
        if dt <= 0.0 && self.eye.is_some() {
            return initial;
        }
        self.eye.replace(eye).map_or(initial, |previous| previous.distance(eye) / dt)
    }

    /// Moves on by `dt` seconds with the arrow wanted along `towards` on the ground.
    pub fn advance(&mut self, towards: Vec2, state: GpsState, deviation: f32, dt: f32) {
        self.pulse = match state {
            GpsState::Searching => (self.pulse + dt * between(PULSE_RATE, deviation)).fract(),
            GpsState::Tracking => (self.pulse - dt * PULSE_SETTLE).max(0.0),
        };
        let wanted = towards.y.atan2(towards.x);
        self.yaw = Some(self.yaw.map_or(wanted, |yaw| turn(yaw, wanted, dt)));
    }

    /// The transform of the arrow at `origin`, for this frame's turn and pulse.
    pub fn transform(&self, origin: Vec3) -> Mat4 {
        transform(origin, self.yaw.unwrap_or(0.0), SCALE * (1.0 + PULSE * (self.pulse * TAU).sin()))
    }
}

fn between([from, to]: [f32; 2], share: f32) -> f32 {
    from + (to - from) * share.clamp(0.0, 1.0)
}

/// `yaw` turned the short way towards `wanted`: faster the farther it has to go, and exactly there once a step reaches it.
fn turn(yaw: f32, wanted: f32, dt: f32) -> f32 {
    let left = (wanted - yaw + PI).rem_euclid(TAU) - PI;
    let step = dt * TAU * between(TURN_RATE, left.abs() / PI);
    if left.abs() <= step {
        return wanted;
    }
    (yaw + step.copysign(left) + PI).rem_euclid(TAU) - PI
}

/// The arrow's transform at `origin` (render space): turned to `yaw` (radians about up, the route's direction), scaled by
/// `scale`.
pub fn transform(origin: Vec3, yaw: f32, scale: f32) -> Mat4 {
    let orientation = Quat::from_rotation_z(yaw) * Quat::from_mat3(&MODEL_TO_FLAT);
    Mat4::from_scale_rotation_translation(Vec3::splat(scale), orientation, origin)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The direction on the ground the drawn point takes at `yaw`.
    fn point_at(yaw: f32) -> Vec3 {
        transform(Vec3::ZERO, yaw, 1.0).transform_vector3(MODEL_POINT)
    }

    #[test]
    fn the_point_runs_along_the_route() {
        for yaw in [0.0_f32, 0.5, -1.2, 2.8] {
            let point = point_at(yaw);
            let wanted = Vec3::new(yaw.cos(), yaw.sin(), 0.0);
            assert!(point.distance(wanted) < 1e-5, "yaw {yaw}: the point goes {point}, the route {wanted}");
        }
    }

    #[test]
    fn the_arrow_lies_flat_with_its_thin_axis_up() {
        let up = transform(Vec3::ZERO, 0.7, 1.0).transform_vector3(Vec3::Y);
        assert!(up.distance(Vec3::Z) < 1e-5, "the model's thin axis goes {up}");
        assert!((MODEL_TO_FLAT.determinant() - 1.0).abs() < 1e-6, "a rotation, not a mirror");
    }

    /// The original chase camera's field of view, about 60 degrees across a 4:3 picture.
    fn lens(roll: Vec3) -> Lens {
        let mut lens = Lens::look_at(Vec3::new(5.0, 6.0, 7.0), Vec3::new(5.0, 16.0, 5.0), 47.0, 0.3, 16.0 / 9.0);
        lens.view = glam::camera::rh::view::look_at_mat4(lens.position, lens.position + lens.forward, roll);
        lens
    }

    #[test]
    fn the_arrow_lies_above_the_middle_of_the_picture_and_follows_the_camera() {
        let lens = lens(Vec3::Z);
        let half = ((47.0_f32.to_radians() * 0.5).tan() * 4.0 / 3.0).atan();
        let seen = |picture| lens.view.transform_point3(place(&lens, picture, None));
        let whole = seen(Picture::Whole);
        assert!(whole.x.abs() < 1e-4, "in the middle from side to side: {whole}");
        assert!((whole.y.atan2(-whole.z) - half * 0.5).abs() < 1e-4, "half of the half field of view up: {whole}");
        assert!((whole.length() - 2.0 * half.cos()).abs() < 1e-4);
        let mirror = seen(Picture::WithMirror);
        assert!((mirror.y - whole.y).abs() < 1e-4 && (mirror.z - whole.z * 1.5).abs() < 1e-4, "{mirror} {whole}");
        let split = seen(Picture::Split);
        assert!((split.y.atan2(-split.z) - half * 0.25).abs() < 1e-4, "{split}");
    }

    #[test]
    fn original_views_take_the_angle_before_widescreen_correction() {
        let mut lens = lens(Vec3::Z);
        lens.fov_y_degrees = 67.27;
        let origin = place(&lens, Picture::Whole, Some(14196.0));
        let p = lens.view.transform_point3(origin);
        assert!((p.y.atan2(-p.z).to_degrees() - 19.495).abs() < 0.01);
        assert!((p.length() - 1.555).abs() < 0.002);
    }

    #[test]
    fn the_camera_can_be_still_while_the_car_moves() {
        let mut motion = Motion::default();
        assert_eq!(motion.camera_speed(Vec3::ZERO, 0.0, 7.0), 7.0);
        assert_eq!(motion.camera_speed(Vec3::ZERO, 0.1, 7.0), 0.0);
        assert_eq!(motion.camera_speed(Vec3::X, 0.25, 7.0), 4.0);
        motion.camera_speed(Vec3::Y, 0.0, 7.0);
        assert_eq!(motion.camera_speed(Vec3::X, 0.25, 7.0), 0.0);
    }

    #[test]
    fn a_new_arrow_points_at_once_and_then_turns_the_short_way() {
        let mut motion = Motion::default();
        motion.advance(Vec2::from_angle(3.0), GpsState::Tracking, 0.0, 0.0);
        assert!((motion.yaw.unwrap() - 3.0).abs() < 1e-5);
        // The other side of PI is a small turn away, at a little over the least rate.
        motion.advance(Vec2::from_angle(-3.0), GpsState::Tracking, 0.0, 0.1);
        let turned = motion.yaw.unwrap() - 3.0;
        assert!(turned > 0.125 * TAU * 0.1 && turned < 0.3 * TAU * 0.1, "{turned}");
        motion.advance(Vec2::from_angle(-3.0), GpsState::Tracking, 0.0, 1.0);
        assert!((motion.yaw.unwrap() + 3.0).abs() < 1e-5, "and it stops on it");
        assert!((turn(0.0, PI * 0.999, 0.1) - TAU * 0.1).abs() < 2e-3, "a whole turn a second when it points away");
    }

    #[test]
    fn the_arrow_pulses_while_searching_and_settles_after() {
        let mut motion = Motion::default();
        let size = |motion: &Motion| motion.transform(Vec3::ZERO).x_axis.truncate().length();
        motion.advance(Vec2::X, GpsState::Searching, 0.0, 0.25 / 1.5);
        assert!((size(&motion) - 0.22).abs() < 1e-4, "a quarter pulse in, at its largest: {}", size(&motion));
        motion.advance(Vec2::X, GpsState::Searching, 1.0, 0.5 / 3.5);
        assert!((size(&motion) - 0.18).abs() < 1e-4, "faster far from the route: {}", size(&motion));
        motion.advance(Vec2::X, GpsState::Tracking, 0.0, 0.5);
        assert!((size(&motion) - 0.2).abs() < 1e-5, "back to its own size: {}", size(&motion));
    }
}
