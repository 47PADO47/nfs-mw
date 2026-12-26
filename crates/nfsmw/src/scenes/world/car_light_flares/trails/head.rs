//! One installed flare on the lens, shared by the first edge of the streak.
use super::super::{CarLightFlares, FlareView, appearance, focal_scale};
use super::Kind;
use crate::settings::{TailTrailStyle, TrailShape};
use blackbox_gfx::{BlendMode, EffectLayer, TexturedEffect};
use glam::Vec3;

pub(super) struct Head {
    pub at: Vec3,
    pub size: Vec3,
    pub facing: f32,
    pub intensity: f32,
    pub share: f32,
}

pub(super) fn draw(
    flares: &CarLightFlares,
    heads: &[Head],
    view: FlareView,
    style: TailTrailStyle,
    fade: f32,
    response: f32,
    out: &mut Vec<TexturedEffect>,
) {
    if heads.is_empty() || style.shape != TrailShape::FlareRibbon || style.head_size == 0 || style.lamp_bloom == 0 {
        return;
    }
    let Some(focal) = focal_scale(view.height, view.fov_degrees) else { return };
    let right = view.forward.cross(Vec3::Z).normalize_or(Vec3::Y);
    let up = right.cross(view.forward).normalize_or(Vec3::Z);
    let size = f32::from(style.head_size.min(200)) / 100.0;
    let emission = f32::from(style.lamp_bloom.min(200)) / 100.0 * response;
    for profile in flares.profiles.iter().filter(|p| p.kind == Kind::Tail).take(2) {
        let mut vertices = Vec::new();
        for head in heads {
            let to_eye = view.camera - head.at;
            let depth = (-to_eye).dot(view.forward);
            let Some((radius, mut color)) =
                appearance(&profile.spec, head.intensity, head.facing, depth / focal, to_eye.length_squared())
            else {
                continue;
            };
            let radius = radius.clamp(0.10, 0.22) * size;
            color[..3].copy_from_slice(&style.tint);
            color[3] = (f32::from(color[3]) * fade * head.share * 0.68).round() as u8;
            let x = right * radius * (head.size.y / 0.20).clamp(0.55, 1.5);
            let y = up * radius * (head.size.z / 0.20).clamp(0.3, 0.9);
            let at = head.at + to_eye.normalize_or_zero() * 0.012;
            EffectLayer::particle_quad(
                &mut vertices,
                [at - x + y, at + x + y, at + x - y, at - x - y],
                color,
                [emission, 0.0],
            );
        }
        if !vertices.is_empty() {
            out.push(TexturedEffect { texture: profile.texture, blend: BlendMode::Additive, vertices });
        }
    }
}
