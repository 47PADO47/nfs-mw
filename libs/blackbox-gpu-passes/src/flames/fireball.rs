//! Packing of a [`Fireball`] into the instance layout the flame volumes share.
use blackbox_gfx::{Fireball, FlameVolume};
use glam::Mat4;

use super::Instance;

pub(super) fn finite(ball: &Fireball) -> bool {
    let sizes = [ball.nozzle_radius, ball.radius, ball.front, ball.back, ball.core, ball.glow, ball.erratic, ball.rise];
    ball.nozzle.is_finite()
        && ball.control.is_finite()
        && ball.tip.is_finite()
        && ball.tip.length_squared() > 1e-6
        && ball.radius > 0.0
        && ball.tips.iter().all(|v| v.is_finite())
        && sizes.iter().all(|v| v.is_finite())
}

/// `from_world` carries the curve instead of an inverse: the shader marches in metres from the nozzle, inside the
/// axis-aligned box of `to_world`.
pub(super) fn instance(volume: &FlameVolume, ball: &Fireball) -> Instance {
    let a = &volume.appearance;
    Instance {
        to_world: volume.to_world.to_cols_array_2d(),
        from_world: Mat4::from_cols(
            ball.nozzle.extend(ball.nozzle_radius.max(0.005)),
            ball.control.extend(ball.radius),
            ball.tip.extend(ball.length()),
            glam::Vec4::new(ball.front, ball.back, a.density.clamp(0.0, 4.0), a.turbulence.clamp(0.0, 2.0)),
        )
        .to_cols_array_2d(),
        parameters: [volume.time, volume.seed, ball.core.clamp(0.0, 2.0), volume.intensity.clamp(0.0, 16.0)],
        root: [ball.tips[0], ball.tips[1], ball.tips[2], 1.0],
        tail: [0.0; 4],
        shape: [ball.erratic.clamp(0.0, 2.0), ball.rise, 0.0, 0.0],
        root_color: a.root_color,
        tail_color: a.tail_color,
        contact_plane: a.contact_plane.to_array(),
    }
}
