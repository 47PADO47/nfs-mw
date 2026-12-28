//! Recorded or procedural displacement in local camera space (docs/specs/nis-optics.md).
use blackbox_chunk::ice::{CameraSample, Key};
use glam::{Mat4, Quat, Vec3};

use crate::viewer::camera::Lens;

pub(super) fn apply(lens: &mut Lens, key: &Key, sample: CameraSample, seconds: f32) {
    let motion = sample.effects;
    let amplitude = motion.amplitude;
    let time = seconds * motion.frequency;
    if amplitude == 0.0 || !amplitude.is_finite() || !time.is_finite() {
        return;
    }
    let delta = match key.effects.shake_hash {
        0 => procedural(time, amplitude, sample.fov),
        _ => {
            let Some(clip) = key.effects.shake_clip.as_deref().filter(|c| !c.is_empty()) else { return };
            recorded(between(clip, time * RATE), amplitude)
        }
    };
    lens.view = delta * lens.view;
    let frame = lens.view.inverse();
    lens.position = frame.w_axis.truncate();
    lens.forward = -frame.z_axis.truncate().normalize_or_zero();
}

/// The recorded poses a second.
const RATE: f32 = 30.0;

/// The pose of the looping `clip` at `at` poses from its start, on a curve through the poses round it. [ours] The PC game
/// holds each pose for a thirtieth of a second, an even two frames at 60 a second; at 116 that is three or four frames of a
/// still camera and then a jump.
fn between(clip: &[[f32; 6]], at: f32) -> [f32; 6] {
    let (index, part) = (at.max(0.0) as usize, at.max(0.0).fract());
    let pose = |offset: usize| clip[(index + clip.len() - 1 + offset) % clip.len()];
    let [before, from, to, after] = std::array::from_fn(pose);
    std::array::from_fn(|i| {
        let (rise, next) = ((to[i] - before[i]) * 0.5, (after[i] - from[i]) * 0.5);
        let step = to[i] - from[i];
        let curve = (3.0 * step - 2.0 * rise - next) + part * (rise + next - 2.0 * step);
        from[i] + part * (rise + part * curve)
    })
}

/// PC view axes are right, down, forward. Ours are right, up, back.
fn recorded(frame: [f32; 6], amplitude: f32) -> Mat4 {
    let [x, y, z, dx, dy, dz] = frame.map(|v| v * amplitude);
    let w = (1.0 - Vec3::new(x, y, z).length()).max(0.0).sqrt();
    let turn = Quat::from_xyzw(x, -y, -z, w).normalize();
    Mat4::from_rotation_translation(turn, Vec3::new(dx, -dy, -dz))
}

fn procedural(time: f32, amplitude: f32, fov: u16) -> Mat4 {
    const STEP: f32 = std::f32::consts::TAU / 65536.0;
    let scale = (f32::from(fov / 2) * STEP).sin() / (5461.0 * STEP).sin();
    let angle = |frequency: f32| {
        let turns = (noise(time * frequency) * amplitude * 65536.0) as i32 / 360;
        let delta = ((turns as f32 * STEP).sin() * scale).clamp(-1.0, 1.0).asin();
        (delta / STEP).trunc() * STEP
    };
    Mat4::from_rotation_y(-angle(1.382)) * Mat4::from_rotation_x(angle(1.618))
}

fn noise(t: f32) -> f32 {
    let mut total = 0.0;
    for octave in 0..6 {
        let scale = (1 << octave) as f32;
        let x = t * scale;
        let i = x.floor() as i32;
        let a = value(i);
        let b = value(i.wrapping_add(1));
        total += (a + (b - a) * (x - x.floor())) / scale;
    }
    total
}

fn value(index: i32) -> f32 {
    use std::num::Wrapping;
    let x = Wrapping((index ^ (index << 13)) as u32);
    let mixed = x * (Wrapping(15731) * x * x + Wrapping(789221)) + Wrapping(0xd208_dd0d);
    1.0 - (mixed.0 & 0x7fff_ffff) as f32 / 1073741824.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translation_and_rotation_are_in_camera_space() {
        let shifted = recorded([0., 0., 0., 0.4, 0.2, -0.5], 0.5);
        assert_eq!(shifted.transform_point3(Vec3::ZERO), Vec3::new(0.2, -0.1, 0.25));
        let rotated = recorded([0., 0.08, 0., 0., 0., 0.], 1.0);
        assert!(rotated.transform_vector3(Vec3::NEG_Z).x > 0.0);
        assert!((rotated.determinant() - 1.0).abs() < 1e-5);
    }

    #[test]
    fn a_recorded_shake_moves_between_its_poses_and_loops() {
        let clip = [0.0, 1.0, 4.0, 1.0].map(|v| [v; 6]);
        for (index, pose) in clip.iter().enumerate() {
            assert_eq!(between(&clip, index as f32), *pose);
        }
        let between = |at: f32| between(&clip, at)[0];
        assert!((1.0..4.0).contains(&between(1.5)));
        assert!((between(3.999) - between(4.001)).abs() < 0.01, "no jump where it starts again");
        let steps = (0..400).map(|i| (between((i + 1) as f32 * 0.01) - between(i as f32 * 0.01)).abs());
        assert!(steps.fold(0.0, f32::max) < 0.05, "no step");
    }

    #[test]
    fn a_frozen_shot_keeps_its_shake_and_zero_amplitude_is_identity() {
        let transform = procedural(2.34, 0.2, 11000);
        assert_eq!(transform, procedural(2.34, 0.2, 11000));
        assert_ne!(transform, procedural(2.64, 0.2, 11000));
        assert_eq!(procedural(2.34, 0.0, 11000), Mat4::IDENTITY);
    }
}
