//! The lit lens of the helicopter's searchlight: a small lamp from the side, a glare for whoever stands in its beam.
use blackbox_gfx::{EffectVertex, effects::FlareSource};
use glam::Vec3;

use super::super::{
    car_light_flares::FlareView,
    local_lights::searchlight::Lens,
    vehicle_effects::geometry::{color, glow},
};

/// The camera's share of the beam: 0 outside about 50 degrees, 1 looking straight into the lamp.
fn facing(lens: &Lens, camera: Vec3) -> f32 {
    let toward = (camera - lens.at).normalize_or_zero().dot(lens.direction);
    let t = ((toward - 0.64) / 0.36).clamp(0.0, 1.0);
    t * t
}

pub(super) fn append(
    glows: &mut Vec<EffectVertex>,
    flares: &mut Vec<FlareSource>,
    lens: Lens,
    view: FlareView,
    weather: f32,
) {
    let depth = (lens.at - view.camera).dot(view.forward);
    if depth <= 0.3 {
        return;
    }
    let glare = facing(&lens, view.camera);
    let hue = [0.88, 0.95, 1.0, 1.0];
    // A lamp a hundred metres up still covers a few pixels.
    let core = (depth * 0.006).clamp(0.16, 0.9);
    glow(glows, lens.at, core, color(hue, lens.level * (0.45 + 0.55 * glare)), view.camera, view.forward);
    let halo = core * (2.5 + 3.5 * glare);
    let haze = lens.level * (0.10 + 0.30 * glare) * (1.0 + 0.5 * weather);
    glow(glows, lens.at, halo, color(hue, haze.min(1.0)), view.camera, view.forward);
    if glare > 0.0 {
        flares.push(FlareSource {
            position: lens.at,
            colour: Vec3::new(0.88, 0.95, 1.0),
            gain: lens.level * glare * (1.0 + 0.5 * weather),
        });
    }
}
