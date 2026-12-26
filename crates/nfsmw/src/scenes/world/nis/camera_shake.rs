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
            let index = (time * 30.0) as usize % clip.len();
            recorded(clip[index], amplitude)
        }
    };
    lens.view = delta * lens.view;
    let frame = lens.view.inverse();
    lens.position = frame.w_axis.truncate();
    lens.forward = -frame.z_axis.truncate().normalize_or_zero();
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
    fn a_frozen_shot_keeps_its_shake_and_zero_amplitude_is_identity() {
        let transform = procedural(2.34, 0.2, 11000);
        assert_eq!(transform, procedural(2.34, 0.2, 11000));
        assert_ne!(transform, procedural(2.64, 0.2, 11000));
        assert_eq!(procedural(2.34, 0.0, 11000), Mat4::IDENTITY);
    }
}
