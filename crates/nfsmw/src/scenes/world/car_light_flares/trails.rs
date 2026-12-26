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

/// Drops path points a distant view can't tell apart. Both ends stay, so the trail keeps its length.
fn thin(path: &mut Vec<Vec3>, distance2: f32) {
    let stride = match distance2 {
        d if d < 40.0 * 40.0 => return,
        d if d < 90.0 * 90.0 => 2,
        _ => 4,
    };
    let last = path.len().saturating_sub(1);
    let mut index = 0;
    path.retain(|_| {
        let keep = index % stride == 0 || index == last;
        index += 1;
        keep
    });
}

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
            let (origin, centre, share, ribbon_share) = lamps.trail_source(lamp);
            let mut path = history.path(centre, length, style.exposure);
            let Some(&start) = path.first() else { continue };
            let at = start + world.transform_vector3(origin - centre);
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
            if ribbon_share == 0.0 || style.width == 0 || style.brightness == 0 {
                continue;
            }
            let range_fade = ((40000.0 - distance2) / 8000.0).clamp(0.0, 1.0);
            let gain = intensity * facing.powi(2) * range_fade * fade * response * ribbon_share;
            let brightness = f32::from(style.brightness.min(200)) / 100.0;
            let glow = f32::from(style.glow.min(200)) / 100.0;
            let width = 0.10 * f32::from(style.width.min(200)) / 100.0 * (size.y / 0.20).sqrt().clamp(0.65, 1.25);
            let seed = centre.y.abs() * 31.0;
            shimmer::apply(&mut path, history.time(), style.turbulence, width, seed);
            thin(&mut path, distance2);
            let softness = f32::from(style.softness.min(200)) / 100.0;
            let metres: f32 = path.windows(2).map(|p| p[0].distance(p[1])).sum();
            let halo = 1.05 + 0.78 * softness;
            let core = 0.39 + 0.16 * softness;
            let amount = f32::from(style.turbulence.min(200)) / 100.0;
            let first = out.len();
            // The lit area of a segmented housing spans all its bulbs. Round pairs instead
            // share the measured housing width, with a separate aperture for each lamp.
            let lens = Vec3::new(0.0, size.y * ribbon_share, size.z);
            let scale = (f32::from(style.width.min(200)) / 100.0).sqrt();
            for (radius, spread, alpha, emission, warmth) in [
                (width * halo, 1.35, 92.0 * glow * 1.8 / halo, brightness * 1.28, 0.04),
                (width * core, 0.80, 204.0 * 0.55 / core, brightness * 3.0, 0.22),
            ] {
                let [r, g, b] = style.tint;
                let peak = f32::from(r.max(g).max(b));
                let color = [r, g, b, (alpha * gain).clamp(0.0, 255.0).round() as u8];
                let start = out.len();
                EffectLayer::ribbon_with_profile(
                    out,
                    &path,
                    color,
                    view.camera,
                    view.forward,
                    |distance, along, side| {
                        let span = (inverse.transform_vector3(side) * lens).length();
                        let aperture = span.clamp(0.09, 0.36) * scale * spread;
                        let beam = radius * (1.0 - 0.58 * along);
                        beam + (aperture - beam) * (-3.15 * distance).exp()
                    },
                );
                let shade = |along: f32| {
                    let phase = history.time() * 5.0 - along * metres * 2.0 + seed;
                    let hot = (1.0 - along * 5.0).max(0.0).powi(2);
                    // Trade coverage for radiance as the lens glow gathers into the streak.
                    let gather = 1.0 - 0.99 * (-20.0 * along).exp();
                    let split_glow = 1.0 + 0.5 * (1.0 - ribbon_share) * (1.0 - 3.0 * along).max(0.0);
                    let variation = 1.0 + 0.04 * amount * phase.sin();
                    let tint = style.tint.map(|channel| {
                        let tint = f32::from(channel);
                        (tint + (peak - tint) * warmth * hot).round() as u8
                    });
                    (along, tint, emission * gather * split_glow * variation * (1.0 - 0.18 * along))
                };
                // A section's vertices share its two edges, and the next section starts at the
                // last edge, so each edge is worked out once.
                let mut edges = [shade(0.0); 2];
                for vertex in &mut out[start..] {
                    let along = vertex.uv[1];
                    if edges.iter().all(|edge| edge.0 != along) {
                        edges = [edges[1], shade(along)];
                    }
                    let (_, tint, emission) = edges[usize::from(edges[1].0 == along)];
                    vertex.color[..3].copy_from_slice(&tint);
                    vertex.detail[0] = emission;
                }
            }
            // The collision box includes the bumper, often well behind the lens. Exclude only the
            // body ahead of this emitter. Scene depth still hides the streak behind visible parts.
            let mut min = pivot - half;
            min.x = centre.x + 0.003;
            EffectLayer::exclude_box(out, first, inverse, min, pivot + half);
        }
        head::draw(self, &heads, view, style, fade, response, &mut layer.textured);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_distant_trail_keeps_its_ends_with_fewer_points() {
        let full: Vec<_> = (0..=62).map(|i| Vec3::X * i as f32).collect();
        for (metres, count) in [(39.0f32, 63), (41.0, 32), (120.0, 17)] {
            let mut path = full.clone();
            thin(&mut path, metres * metres);
            assert_eq!((path.len(), path[0], path[path.len() - 1]), (count, full[0], full[62]));
        }
    }
}
