//! Depth-tested lens and camera glare for powered street fixtures.
use blackbox_gfx::{EffectLayer, EffectVertex};
use glam::Vec3;

use super::super::{
    car_light_flares::FlareView,
    vehicle_effects::geometry::{color, glow},
};

use super::super::local_lights::city::Style;
use super::super::local_lights::{StreetGlow, street_tint};

/// Reuse the installed glass triangles in reflection and main views. A millimetre-scale
/// bias keeps the emitting skin clear of the textured mesh without a second floating plate.
fn lens(out: &mut Vec<EffectVertex>, lamp: &StreetGlow, tint: Vec3, gain: f32, strength: f32, camera: Vec3) {
    let Some((pose, points)) = &lamp.lens else { return };
    // Broad frosted panes need less radiance than a focussed road bulb.
    // Limit the colour before the sRGB pass decodes it, rather than only
    // scaling alpha after the decode, which can still clip all three channels.
    let frosted = matches!(lamp.style, Style::Cluster | Style::Globe | Style::Banner | Style::Court | Style::Cage);
    let power = match frosted {
        true => (1.70 * strength).clamp(1.0, 2.8),
        false => (2.8 * strength).clamp(1.0, 6.0),
    };
    let rgb = match frosted {
        true => (tint / tint.max_element()).map(f32::sqrt),
        false => tint.map(f32::sqrt),
    }
    .extend(1.0)
    .to_array();
    let up = pose.z_axis.truncate().normalize_or_zero();
    for &point in points.iter() {
        let v = pose.transform_point3(point);
        let offset = v - lamp.at;
        let height = offset.dot(up);
        let side = offset - up * height;
        // A cluster has several optical centres. Bias each pane toward
        // the eye so inner faces never get pushed behind their own glass.
        let pos = match lamp.style {
            Style::Road => v + 0.003 * side.normalize_or_zero() - up * 0.003,
            _ => v + (camera - v).normalize_or_zero() * 0.004,
        };
        // Keep the cap dark. On the lower glass, light is strongest on the underside.
        let falloff = match lamp.style {
            Style::Road => 1.0 - (height / 0.145).clamp(0.0, 1.0),
            Style::Tube => 0.55,
            Style::Cluster => 0.42 - 0.16 * height,
            // Both lanterns also receive optical scatter across the centre of the pane.
            Style::Banner => 0.31 - 0.20 * height,
            Style::Globe => 0.29 - 0.12 * (height * 3.8).powi(2).min(1.0),
            Style::Flood | Style::Tower => 0.68,
            _ => 0.50,
        };
        out.push(EffectVertex {
            position: pos.to_array(),
            color: color(rgb, gain.min(1.0) * falloff),
            uv: [0.5; 2],
            detail: [power, -1.0],
        });
    }
}

pub(super) fn append(
    out: &mut Vec<EffectVertex>,
    lenses: &mut Vec<EffectVertex>,
    lamp: &StreetGlow,
    view: FlareView,
    strength: f32,
    optics: Option<f32>,
) {
    let at = lamp.at;
    let depth = (at - view.camera).dot(view.forward);
    let gain = lamp.intensity * strength;
    if gain <= 0.0 {
        return;
    }
    if lamp.glass {
        return;
    }
    let tint = match lamp.style {
        Style::Road => street_tint(lamp.x, lamp.y),
        _ => lamp.style.tint(),
    };
    if lamp.style.warning() {
        if depth <= 0.3 {
            return;
        }
        // The animated face supplies the symbol. A restrained, depth-tested
        // halo lets the colour carry in rain without obscuring its outline.
        let panel = matches!(lamp.style, Style::LaneCross | Style::LaneArrow);
        let offset = if panel { 0.0 } else { 0.18 };
        let center = at + (view.camera - at).normalize_or_zero() * offset;
        let haze = gain * (1.0 + 0.5 * optics.unwrap_or_default());
        let radius = (depth.sqrt() * 0.15).clamp(0.52, 1.8);
        let hue = tint.extend(1.0).to_array();
        glow(out, center, radius, color(hue, 0.30 * haze), view.camera, view.forward);
        if !panel {
            glow(out, center, radius * 0.42, color(hue, 0.65 * gain), view.camera, view.forward);
        }
        return;
    }
    let lens_tint = match optics {
        Some(_) => tint,
        None => Vec3::new(1.0, 0.92, 0.72),
    };
    lens(lenses, lamp, lens_tint, gain, strength, view.camera);
    if !lamp.style.optics() {
        return;
    }
    if depth <= 0.0 {
        return;
    }
    let focal = (view.height as f32 * 0.5) / (view.fov_degrees.to_radians() * 0.5).tan().max(0.01);
    let core_radius = (depth * 1.2 / focal.max(1.0)).clamp(0.05, 1.2);
    let halo_radius = (core_radius * 3.0).clamp(0.18, 3.5);
    let center = at + (view.camera - at).normalize_or_zero() * 0.025;
    if let Some(weather) = optics {
        scatter(out, center, view, depth, tint, gain, weather);
    }
    let halo = color([1.0, 0.87, 0.68, 1.0], gain * 0.12);
    glow(out, center, halo_radius, halo, view.camera, view.forward);
    // The lens owns the close-up shape; a small camera-facing core only fills in at distance.
    let distant = ((depth - 25.0) / 75.0).clamp(0.0, 1.0);
    let core = color([1.0, 0.98, 0.92, 1.0], gain * (0.16 + 0.5 * distant));
    let first = out.len();
    glow(out, center, core_radius, core, view.camera, view.forward);
    // HDR scenes can bloom from the bulb; ordinary LDR targets still clamp safely.
    for vertex in &mut out[first..] {
        vertex.detail[0] = (3.0 * strength).clamp(1.0, 6.0);
    }
}

/// The soft ball of light that fog makes of a lamp.
pub(super) fn halo(out: &mut Vec<EffectVertex>, lamp: &StreetGlow, view: FlareView, strength: f32) {
    let depth = (lamp.at - view.camera).dot(view.forward);
    let gain = lamp.intensity * strength;
    if gain <= 0.0 || depth <= 0.7 || !lamp.style.optics() {
        return;
    }
    let tint = match lamp.style {
        Style::Road => street_tint(lamp.x, lamp.y),
        _ => lamp.style.tint(),
    };
    let hue = (tint / tint.max_element()).extend(1.0).to_array();
    // One that is right overhead would fill the picture.
    let near = ((depth - 3.0) / 15.0).clamp(0.0, 1.0);
    for (radius, energy) in [(6.5, 0.10), (2.6, 0.16)] {
        glow(out, lamp.at, radius, color(hue, energy * gain * near), view.camera, view.forward);
    }
}

// Use the same depth-tested glow pass as the bulb. The screen-space pass adds
// the vertical streak after testing the source against depth. Angular size falls off more slowly than the lens.
fn scatter(
    out: &mut Vec<EffectVertex>,
    center: Vec3,
    view: FlareView,
    depth: f32,
    tint: Vec3,
    gain: f32,
    weather: f32,
) {
    if depth < 0.7 {
        return;
    }
    let to_eye = (view.camera - center).normalize_or(-view.forward);
    let right = to_eye.cross(Vec3::Z).normalize_or(Vec3::Y);
    let up = right.cross(to_eye).normalize_or(Vec3::Z);
    let radius = (depth.sqrt() * 0.39).min(5.5);
    let falloff = gain * (1.0 + 0.72 * weather) / (1.0 + depth * 0.009);
    let hue = (tint / tint.max_element()).extend(1.0).to_array();
    for (width, height, energy) in [(1.0, 1.0, 0.085), (0.32, 0.32, 0.19)] {
        let x = right * radius * width;
        let y = up * radius * height;
        EffectLayer::quad(
            out,
            [center - x - y, center + x - y, center + x + y, center - x + y],
            color(hue, energy * falloff),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> StreetGlow {
        let at = Vec3::X * 30.0;
        StreetGlow {
            style: Style::Road,
            at,
            intensity: 1.0,
            x: Vec3::Y * 0.2,
            y: Vec3::X * 0.1,
            glass: false,
            lens: Some((
                glam::Mat4::from_translation(at),
                std::sync::Arc::from([Vec3::Y * 0.2, -Vec3::Y * 0.2, Vec3::X * 0.1]),
            )),
        }
    }

    #[test]
    fn frosted_panes_keep_tint_and_highlight_headroom_at_default_glow() {
        for style in [Style::Cluster, Style::Globe, Style::Banner] {
            let lamp = StreetGlow { style, ..sample() };
            let mut glass = Vec::new();
            lens(&mut glass, &lamp, style.tint(), 0.8, 0.8, Vec3::ZERO);
            assert_eq!(glass.len(), 3);
            for v in glass {
                assert_eq!(v.color[2] > v.color[0], style != Style::Banner);
                let peak = ((v.detail[0] + 0.055) / 1.055).powf(2.4) * f32::from(v.color[3]) / 255.0;
                let limit = if style.optics() { 0.60 } else { 0.85 };
                assert!((0.4..limit).contains(&peak), "{style:?} pane peak {peak}");
            }
        }
    }

    #[test]
    fn lens_follows_mesh_and_remains_available_to_reflections() {
        let lamp = sample();
        let mut glows = Vec::new();
        let mut lenses = Vec::new();
        let mut view = FlareView { glare: 0.0, camera: Vec3::ZERO, forward: Vec3::X, fov_degrees: 60.0, height: 1080 };
        append(&mut glows, &mut lenses, &lamp, view, 0.0, None);
        assert!(glows.is_empty() && lenses.is_empty());
        append(&mut glows, &mut lenses, &lamp, view, 1.0, None);
        assert_eq!(lenses.len(), 3);
        assert!((Vec3::from_array(lenses[0].position) - (lamp.at + lamp.x)).length() < 0.005);
        assert!(glows[6].color[3] > glows[0].color[3]);
        view.forward = -Vec3::X;
        glows.clear();
        append(&mut glows, &mut lenses, &lamp, view, 1.0, None);
        assert!(glows.is_empty());
        assert_eq!(lenses.len(), 6);
    }

    #[test]
    fn street_optics_scatter_tracks_weather_without_changing_lens_count() {
        let view = FlareView { glare: 0.0, camera: Vec3::ZERO, forward: Vec3::X, fov_degrees: 55.0, height: 1080 };
        let lamp = sample();
        let sample = |rain| {
            let mut glows = Vec::new();
            let mut lenses = Vec::new();
            append(&mut glows, &mut lenses, &lamp, view, 1.0, Some(rain));
            assert_eq!(lenses.len(), 3);
            assert_eq!(glows.len(), 24);
            glows[0].color[3]
        };
        assert!(sample(1.0) > sample(0.0));
    }

    #[test]
    fn a_lamp_has_a_wide_halo_in_fog_alone() {
        let view = FlareView { glare: 0.0, camera: Vec3::ZERO, forward: Vec3::X, fov_degrees: 55.0, height: 1080 };
        let mut glows = Vec::new();
        halo(&mut glows, &sample(), view, 0.0);
        assert!(glows.is_empty());
        halo(&mut glows, &sample(), view, 1.0);
        assert!(glows.iter().any(|vertex| Vec3::from_array(vertex.position).distance(sample().at) > 6.0));
    }

    #[test]
    fn lanterns_glow_without_a_fake_lens_unless_their_glass_emits() {
        let view = FlareView { glare: 0.0, camera: Vec3::ZERO, forward: Vec3::X, fov_degrees: 60.0, height: 1080 };
        let mut glows = Vec::new();
        let mut lenses = Vec::new();
        append(&mut glows, &mut lenses, &StreetGlow { lens: None, ..sample() }, view, 1.0, None);
        assert_eq!(glows.len(), 12, "an unsplit lantern keeps its halo and core");
        assert!(lenses.is_empty(), "no lens panel is guessed for a lantern");
        glows.clear();
        append(&mut glows, &mut lenses, &StreetGlow { glass: true, lens: None, ..sample() }, view, 1.0, None);
        assert!(glows.is_empty() && lenses.is_empty(), "emissive glass replaces the sprite");
    }
}
