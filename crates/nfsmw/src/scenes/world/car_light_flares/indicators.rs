//! The flashing indicators: the lens itself lights up in its own shape, with a small soft glow round it. Far away, where the
//! lens is a few pixels, a dot takes its place.

use blackbox_gfx::{BlendMode, EffectLayer, EffectVertex, TextureHandle, TexturedEffect};
use glam::{Mat4, Vec3};
use nfsmw_data::car::indicators::Colour;

use super::{FlareView, focal_scale};
use crate::scenes::world::car_lights::{Indicator, LampState};

const MAX_DISTANCE: f32 = 180.0;
/// Metres before that over which the lamp fades.
const FADE: f32 = 50.0;
/// Half the size of the dot of a far lamp, pixels, and the sizes of the lens between which the dot takes over.
const DOT: f32 = 1.8;
const LENS_FROM: f32 = 2.0;
const LENS_ALONE: f32 = 6.0;
/// The lens is seen up to this far round the car: added to the cosine off its axis.
const WRAP: f32 = 0.30;
/// The light lies this far (metres) over the painted lens, and this share of the distance: the depth buffer is coarser there.
const LIFT: f32 = 0.004;
const LIFT_FAR: f32 = 0.0015;
/// Light of the lens as a multiple of its colour: it reads in sunlight.
const BRIGHTNESS: f32 = 2.2;
/// The glow reaches this far (metres) past the lens. Its strength by day and with the headlights on.
const GLOW_REACH: f32 = 0.12;
const GLOW_DAY: f32 = 0.22;
const GLOW_NIGHT: f32 = 0.42;

fn light(colour: Colour) -> [u8; 3] {
    match colour {
        Colour::Amber => [255, 88, 4],
        Colour::Red => [255, 26, 10],
    }
}

/// `texture` is the soft round sprite of the lamps; its middle is full white.
pub(super) fn draw(
    texture: TextureHandle,
    lamps: &[Indicator],
    world: Mat4,
    state: LampState,
    view: FlareView,
    out: &mut Vec<TexturedEffect>,
) {
    let levels = state.indicators.map(Option::unwrap_or_default);
    if state.dark || levels == [0.0; 2] {
        return;
    }
    let Some(focal) = focal_scale(view.height, view.fov_degrees) else { return };
    let right = view.forward.cross(Vec3::Z).normalize_or(Vec3::Y);
    let up = right.cross(view.forward).normalize_or(Vec3::Z);
    let glow = GLOW_DAY + (GLOW_NIGHT - GLOW_DAY) * state.beam_level();
    let mut vertices = Vec::new();
    for lamp in lamps.iter().filter(|lamp| state.broken & lamp.flags == 0) {
        let at = world.transform_point3(lamp.lens.centre);
        let to_eye = view.camera - at;
        let (depth, distance) = ((-to_eye).dot(view.forward), to_eye.length());
        let level = levels[usize::from(!lamp.left)];
        if level <= 0.0 || depth <= 0.3 || distance >= MAX_DISTANCE {
            continue;
        }
        let sight = to_eye / distance;
        let axis = world.transform_vector3(lamp.lens.direction).normalize_or_zero();
        let facing = ((axis.dot(sight) + WRAP) / (1.0 + WRAP)).clamp(0.0, 1.0).sqrt();
        let strength = level * facing * ((MAX_DISTANCE - distance) / FADE).clamp(0.0, 1.0);
        if strength <= 0.0 {
            continue;
        }
        let [r, g, b] = light(lamp.colour);
        let alpha = |share: f32| (strength * share * 255.0).clamp(0.0, 255.0) as u8;
        let pixels = lamp.lens.radius * focal / depth;
        let near = ((pixels - LENS_FROM) / (LENS_ALONE - LENS_FROM)).clamp(0.0, 1.0);
        if near > 0.0 {
            let lift = (axis + sight) * (LIFT + LIFT_FAR * distance);
            vertices.extend(lamp.lens.points.iter().map(|point| EffectVertex {
                position: (world.transform_point3(point.at) + lift).to_array(),
                color: [r, g, b, alpha(point.level * near)],
                uv: [0.5; 2],
                detail: [BRIGHTNESS, 0.0],
            }));
        }
        let mut dot = |half: f32, alpha: u8, brightness: f32| {
            let at = at + axis * 0.02 + sight * 0.05;
            let (x, y) = (right * half, up * half);
            let corners = [at - x + y, at + x + y, at + x - y, at - x - y];
            EffectLayer::particle_quad(&mut vertices, corners, [r, g, b, alpha], [brightness, 0.0]);
        };
        let pixel = depth / focal;
        // The sprite fades to its edge, so it is drawn wider than the light it stands for.
        dot((lamp.lens.radius + GLOW_REACH).max(pixel * DOT * 2.5), alpha(glow), 0.0);
        if near < 1.0 {
            dot((lamp.lens.radius * 1.5).max(pixel * DOT), alpha(1.0 - near), BRIGHTNESS);
        }
    }
    if !vertices.is_empty() {
        out.push(TexturedEffect { texture, blend: BlendMode::Additive, vertices });
    }
}

#[cfg(test)]
mod tests {
    use nfsmw_data::car::indicators::End;

    use super::*;
    use crate::scenes::world::car_lights::{Lens, Point};

    fn lamp(y: f32) -> Indicator {
        let at = Vec3::new(2.0, y, 0.6);
        let corners = [Vec3::ZERO, Vec3::Y * 0.1, Vec3::Z * 0.1];
        let lens = Lens {
            points: corners.map(|corner| Point { at: at + corner, level: 1.0 }).to_vec(),
            centre: at,
            direction: Vec3::X,
            radius: 0.06,
        };
        let left = y > 0.0;
        Indicator { left, end: End::Front, colour: Colour::Amber, lens, flags: if left { 1 } else { 2 } }
    }

    fn seen_from(camera: Vec3, state: LampState) -> Vec<EffectVertex> {
        let forward = (Vec3::new(2.0, 0.0, 0.6) - camera).normalize();
        let view = FlareView { glare: 0.0, camera, forward, fov_degrees: 60.0, height: 1080 };
        let mut out = Vec::new();
        draw(TextureHandle::from_raw(1), &[lamp(0.7), lamp(-0.7)], Mat4::IDENTITY, state, view, &mut out);
        out.into_iter().flat_map(|batch| batch.vertices).collect()
    }

    fn left() -> LampState {
        LampState { indicators: [Some(1.0), None], ..LampState::default() }
    }

    #[test]
    fn only_the_side_that_is_lit_is_drawn_and_only_from_the_front() {
        let front = Vec3::new(7.0, 0.0, 1.0);
        // A lens of one piece and its glow.
        assert_eq!(seen_from(front, left()).len(), 3 + 6);
        assert!(seen_from(front, left()).iter().all(|vertex| vertex.position[1] > 0.3));
        assert_eq!(seen_from(front, LampState { indicators: [Some(1.0); 2], ..left() }).len(), 18);
        for off in [
            LampState { broken: 1, ..left() },
            LampState { dark: true, ..left() },
            LampState { indicators: [Some(0.0), None], ..left() },
            LampState::default(),
        ] {
            assert!(seen_from(front, off).is_empty());
        }
        assert!(seen_from(Vec3::new(-12.0, 0.0, 1.5), left()).is_empty(), "not through the car");
        assert!(seen_from(Vec3::new(400.0, 0.0, 1.5), left()).is_empty());
    }

    #[test]
    fn a_far_lamp_is_a_dot_of_a_few_pixels() {
        let far = seen_from(Vec3::new(110.0, 0.0, 1.5), left());
        assert_eq!(far.len(), 12, "the glow and the dot, no lens");
        let half = far[6..].iter().map(|v| v.position[1]).fold(f32::NEG_INFINITY, f32::max) - 0.7;
        let pixels = half * focal_scale(1080, 60.0).unwrap() / 108.0;
        assert!((0.9..4.0).contains(&pixels), "{pixels}");
    }
}
