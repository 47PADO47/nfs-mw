//! Enhanced NOS ribbons use the actual lamp paths, independently of physics tick count.
use blackbox_gfx::EffectLayer;
use glam::{Mat4, Vec3};

use super::{CarLightFlares, FlareView};
use crate::scenes::world::{
    car_lights::{CarLights, Kind, LampState},
    tail_light_trails::TailLightTrails,
};
use crate::settings::TailTrailStyle;
mod head;
mod shimmer;

impl CarLightFlares {
    #[allow(clippy::too_many_arguments)]
    pub fn draw_smooth_trails(
        &self,
        lamps: &CarLights,
        history: &TailLightTrails,
        world: Mat4,
        state: LampState,
        view: FlareView,
        style: TailTrailStyle,
        bounds: nfsmw_data::car::physics::CarBounds,
        layer: &mut EffectLayer,
    ) {
        if !style.enabled || !style.enhanced {
            return;
        }
        // A car without an installed rear flare profile must not gain invented lamps.
        if !self.profiles.iter().any(|p| p.kind == Kind::Tail) {
            return;
        }
        let response = style.speed_gain(history.speed());
        let length = (f32::from(style.length) * (1.0 + (response - 1.0) * 0.5)).round().clamp(0.0, 200.0) as u16;
        let release = history.fade();
        let fade = release * history.engagement(style.engagement);
        if fade <= 0.0 || length == 0 || style.exposure == 0 {
            return;
        }
        // The lamp surface switches off immediately. Already emitted light must finish its
        // fade even when automatic lights have extinguished the daytime running lights.
        let mut state = state;
        if release < 1.0 {
            state.nos_glow = style.lamp_level(history.speed());
        }
        let pivot = super::super::space::to_render(bounds.pivot.to_array());
        let half = bounds.half_dimensions;
        let half = Vec3::new(half.z, half.x, half.y);
        let inverse = world.inverse();
        let mut heads = Vec::new();
        let out = &mut layer.streaks;
        for (lamp, intensity) in super::intensity::samples(lamps, state) {
            if lamp.kind != Kind::Tail || intensity <= 0.0 {
                continue;
            }
            let (origin, centre, share) = lamps.trail_source(lamp);
            let mut path = history.path(centre, length, style.exposure);
            if origin != centre {
                converge(&mut path, world.transform_vector3(origin - centre));
            }
            let Some(&at) = path.first() else { continue };
            let to_eye = view.camera - at;
            let distance2 = to_eye.length_squared();
            if !distance2.is_finite() || distance2 >= 40000.0 || (-to_eye).dot(view.forward) <= 0.3 {
                continue;
            }
            // Some rear markers have their up axis in the direction slot.
            let direction = match lamp.direction.z.abs() > 0.99 {
                true => Vec3::NEG_X,
                false => lamp.direction,
            };
            let facing = world.transform_vector3(direction).normalize_or_zero().dot(to_eye.normalize_or_zero());
            if facing <= 0.0 {
                continue;
            }
            let size = match style.follow_lamp {
                true => lamps.aperture(lamp.at),
                false => Vec3::new(0.0, 0.20, 0.11),
            };
            heads.push(head::Head { at, size, facing, intensity, share });
            if style.width == 0 || style.brightness == 0 {
                continue;
            }
            let range_fade = ((40000.0 - distance2) / 8000.0).clamp(0.0, 1.0);
            let gain = intensity * facing.powi(2) * range_fade * fade * response * share;
            let brightness = f32::from(style.brightness.min(200)) / 100.0;
            let glow = f32::from(style.glow.min(200)) / 100.0;
            let width = 0.10 * f32::from(style.width.min(200)) / 100.0 * (size.y / 0.20).sqrt().clamp(0.65, 1.25);
            let seed = centre.y.abs() * 31.0;
            shimmer::apply(&mut path, history.time(), style.turbulence, width, seed);
            let softness = f32::from(style.softness.min(200)) / 100.0;
            let halo = 1.0 + 0.65 * softness;
            let core = 0.25 + 0.11 * softness;
            let first = out.len();
            for (radius, alpha, emission, warmth) in [
                (width * halo, 85.0 * glow * 1.65 / halo, brightness * 1.2, 0.08),
                (width * core, 210.0 * 0.36 / core, brightness * 3.2, 0.48),
            ] {
                let [r, g, b] = style.tint;
                let peak = f32::from(r.max(g).max(b));
                let color = [r, g, b, (alpha * gain).clamp(0.0, 255.0).round() as u8];
                let start = out.len();
                EffectLayer::ribbon(out, &path, radius, color, view.camera, view.forward);
                for vertex in &mut out[start..] {
                    let along = vertex.uv[1];
                    // Narrow the Gaussian as the streak approaches the camera, keeping its centre fixed.
                    vertex.uv[0] = 0.5 + (vertex.uv[0] - 0.5) * (1.0 + 2.2 * along);
                    let phase = history.time() * 12.0 - along * 6.0 + seed;
                    let amount = f32::from(style.turbulence.min(200)) / 100.0;
                    let hot = (1.0 - along * 6.0).max(0.0).powi(2);
                    for channel in &mut vertex.color[..3] {
                        let tint = f32::from(*channel);
                        *channel = (tint + (peak - tint) * warmth * hot).round() as u8;
                    }
                    vertex.detail[0] = emission * (1.0 + 0.05 * amount * phase.sin()) * (1.0 - 0.45 * along);
                }
            }
            // The collision box includes the bumper, often well behind the lens. Exclude only the
            // body ahead of this emitter. Scene depth still hides the streak behind visible parts.
            let mut min = pivot - half;
            min.x = origin.x + 0.003;
            EffectLayer::exclude_box(out, first, inverse, min, pivot + half);
        }
        head::draw(self, &heads, view, style, fade, response, &mut layer.textured);
    }
}

// Ease each bulb into the shared historical path over the first metre. A fixed distance keeps
// the strands from stretching apart when speed or exposure changes.
fn converge(path: &mut [Vec3], offset: Vec3) {
    let Some(mut previous) = path.first().copied() else { return };
    let mut distance = 0.0;
    for point in path {
        distance += point.distance(previous);
        if distance >= 1.0 {
            break;
        }
        previous = *point;
        *point += offset * (1.0 - distance * distance * (3.0 - 2.0 * distance));
    }
}
