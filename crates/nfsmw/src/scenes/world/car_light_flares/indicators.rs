//! The flashing amber of the indicators: a bright lens that reads by day, and a glow around it after dark.

use blackbox_gfx::{BlendMode, EffectLayer, TextureHandle, TexturedEffect};
use glam::{Mat4, Vec3};

use super::{FlareView, focal_scale};
use crate::scenes::world::car_lights::{Indicator, LampState};

const MAX_DISTANCE: f32 = 180.0;
/// Metres before that over which the lamp fades.
const FADE: f32 = 50.0;
/// A lamp keeps at least this size on the screen, half a side in pixels.
const LEAST_PIXELS: f32 = 2.2;
/// Half the size (metres) of the smallest lens that is drawn: smaller ones are lost in daylight.
const LEAST_LENS: glam::Vec2 = glam::Vec2::new(0.075, 0.055);
/// The lens is seen up to this far round the side of the car: added to the cosine off its axis.
const WRAP: f32 = 0.35;
const LENS: [u8; 3] = [255, 120, 10];
const GLOW: [u8; 3] = [255, 96, 6];
/// Radius (metres) of the glow, and its strength by day and with the headlights on.
const GLOW_RADIUS: f32 = 0.42;
const GLOW_DAY: f32 = 0.55;
const GLOW_NIGHT: f32 = 0.75;

pub(super) fn draw(
    texture: TextureHandle,
    lamps: &[Indicator],
    frames: impl Iterator<Item = Mat4>,
    state: LampState,
    view: FlareView,
    out: &mut Vec<TexturedEffect>,
) {
    if state.dark || state.indicators == [0.0; 2] {
        return;
    }
    let Some(focal) = focal_scale(view.height, view.fov_degrees) else { return };
    let right = view.forward.cross(Vec3::Z).normalize_or(Vec3::Y);
    let up = right.cross(view.forward).normalize_or(Vec3::Z);
    let glow = GLOW_DAY + (GLOW_NIGHT - GLOW_DAY) * state.beam_level();
    let mut vertices = Vec::new();
    for world in frames {
        for lamp in lamps.iter().filter(|lamp| state.broken & lamp.flags == 0) {
            let level = state.indicators[usize::from(!lamp.left)];
            let at = world.transform_point3(lamp.at);
            let to_eye = view.camera - at;
            let (depth, distance) = ((-to_eye).dot(view.forward), to_eye.length());
            if level <= 0.0 || depth <= 0.3 || distance >= MAX_DISTANCE {
                continue;
            }
            let sight = to_eye / distance;
            let axis = world.transform_vector3(lamp.direction).normalize_or_zero();
            let facing = ((axis.dot(sight) + WRAP) / (1.0 + WRAP)).clamp(0.0, 1.0).sqrt();
            let strength = level * facing * ((MAX_DISTANCE - distance) / FADE).clamp(0.0, 1.0);
            if strength <= 0.0 {
                continue;
            }
            let least = LEAST_PIXELS * depth / focal;
            let at = at + axis * 0.03 + sight * 0.06;
            let mut quad = |x: f32, y: f32, [r, g, b]: [u8; 3], alpha: f32| {
                let (x, y) = (right * x, up * y);
                EffectLayer::particle_quad(
                    &mut vertices,
                    [at - x + y, at + x + y, at + x - y, at - x - y],
                    [r, g, b, (alpha * 255.0) as u8],
                    [0.0; 2],
                );
            };
            // The sprite fades to its edge, so it is drawn wider than the lens. Twice, for a core that is brighter than a
            // sunlit car.
            let half = (lamp.half.max(LEAST_LENS) * 1.5).max(glam::Vec2::splat(least));
            quad(half.x, half.y, LENS, strength);
            quad(half.x * 0.8, half.y * 0.8, LENS, strength);
            let radius = GLOW_RADIUS.max(least * 2.5);
            quad(radius, radius * 0.8, GLOW, strength * glow);
        }
    }
    if !vertices.is_empty() {
        out.push(TexturedEffect { texture, blend: BlendMode::Additive, vertices });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen_from(camera: Vec3, state: LampState) -> usize {
        let lamp = |y: f32, left| Indicator {
            at: Vec3::new(2.0, y, 0.6),
            direction: Vec3::X,
            left,
            half: glam::Vec2::splat(0.05),
            flags: if left { 1 } else { 2 },
            lens: true,
        };
        let forward = (Vec3::new(2.0, 0.0, 0.6) - camera).normalize();
        let view = FlareView { glare: 0.0, camera, forward, fov_degrees: 60.0, height: 1080 };
        let mut out = Vec::new();
        let lamps = [lamp(0.7, true), lamp(-0.7, false)];
        draw(TextureHandle::from_raw(1), &lamps, std::iter::once(Mat4::IDENTITY), state, view, &mut out);
        out.iter().map(|batch| batch.vertices.len()).sum::<usize>() / 18
    }

    #[test]
    fn only_the_side_that_is_lit_is_drawn_and_only_from_the_front() {
        let front = Vec3::new(12.0, 0.0, 1.5);
        let left = LampState { indicators: [1.0, 0.0], ..Default::default() };
        assert_eq!(seen_from(front, left), 1);
        assert_eq!(seen_from(front, LampState { indicators: [1.0; 2], ..left }), 2);
        assert_eq!(seen_from(front, LampState { broken: 1, ..left }), 0);
        assert_eq!(seen_from(front, LampState { dark: true, ..left }), 0);
        assert_eq!(seen_from(front, LampState::default()), 0);
        assert_eq!(seen_from(Vec3::new(-12.0, 0.0, 1.5), left), 0, "not through the car");
        assert_eq!(seen_from(Vec3::new(400.0, 0.0, 1.5), left), 0);
    }
}
