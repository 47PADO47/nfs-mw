//! Enhanced activity marker rings: each installed `CHECKPOINT_GEOMETRY_*` band keeps its colour, strength and size,
//! drawn as a glowing shell with a ground contact glow instead of the textured band (`world-activity-icons.md`).
use std::collections::HashMap;

use blackbox_gfx::MarkerRing;
use blackbox_hash::bstring_hash;
use blackbox_solid::Solid;
use glam::Vec3;

use super::entry_marks::{DRAW_RANGE, VisibleIcon};

const MODEL_PREFIX: &str = "CHECKPOINT_GEOMETRY_";
/// The vertex alpha most bands peak at; a band's strength is relative to it.
const COMMON_ALPHA: f32 = 63.0 / 255.0;
/// Emission of a band of the common strength.
const INTENSITY: f32 = 1.1;
/// Wall thickness of the shell: thin enough for a crisp edge-on rim.
const SHELL: f32 = 0.22;
/// The distance, as a share of the admission range, from which the ring fades out.
const FADE_START: f32 = 0.7;

/// What the enhanced ring takes from an installed marker band.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::scenes::world) struct RingShape {
    /// Linear colour of the band's vertices.
    color: [f32; 3],
    /// Peak vertex alpha of the band, 0 to 1.
    strength: f32,
    /// Outer radius of the band.
    radius: f32,
    /// Top of the band above the marker's position.
    top: f32,
}

/// The shape of a marker band: its brightest vertex colour and alpha, outer radius and top. `None` for a solid without
/// vertices or with no visible band.
pub(in crate::scenes::world) fn ring_shape(solid: &Solid) -> Option<RingShape> {
    let peak = solid.vertices.iter().max_by_key(|v| v.color_bgra[3])?;
    let [b, g, r, a] = peak.color_bgra;
    let radius = solid.vertices.iter().map(|v| v.position[0].hypot(v.position[1])).fold(0.0, f32::max);
    let top = solid.vertices.iter().map(|v| v.position[2]).fold(f32::MIN, f32::max);
    if a == 0 || radius <= SHELL || top <= 0.0 {
        return None;
    }
    let color = [r, g, b].map(|c| srgb_to_linear(f32::from(c) / 255.0));
    Some(RingShape { color, strength: f32::from(a) / 255.0, radius, top })
}

/// The ring shapes of the installed marker bands, by model name hash.
pub(in crate::scenes::world) fn shapes(solids: &[Solid]) -> HashMap<u32, RingShape> {
    solids
        .iter()
        .filter(|solid| solid.name.starts_with(MODEL_PREFIX))
        .filter_map(|solid| Some((solid.name_hash, ring_shape(solid)?)))
        .collect()
}

/// The enhanced ring of every visible icon whose band is known, faded out towards the admission range.
pub(in crate::scenes::world) fn rings(
    icons: &[VisibleIcon],
    shapes: &HashMap<u32, RingShape>,
    camera: Vec3,
    time: f32,
    out: &mut Vec<MarkerRing>,
) {
    for item in icons {
        let Some(shape) = shapes.get(&bstring_hash(item.model())) else { continue };
        let base = item.position();
        let distance = base.distance(camera);
        let fade = 1.0 - smoothstep(DRAW_RANGE * FADE_START, DRAW_RANGE, distance);
        out.push(MarkerRing {
            base,
            radius: shape.radius,
            inner_radius: shape.radius - SHELL,
            height: shape.top,
            color: shape.color,
            intensity: INTENSITY * shape.strength / COMMON_ALPHA,
            time,
            fade,
        });
    }
}

/// A known band, for tests of the callers.
#[cfg(test)]
pub(super) fn test_shape() -> RingShape {
    RingShape { color: [1.0, 0.5, 0.0], strength: COMMON_ALPHA, radius: 4.0, top: 1.8 }
}

fn smoothstep(edge0: f32, edge1: f32, x: f32) -> f32 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

fn srgb_to_linear(c: f32) -> f32 {
    match c <= 0.04045 {
        true => c / 12.92,
        false => ((c + 0.055) / 1.055).powf(2.4),
    }
}

#[cfg(test)]
mod tests {
    use blackbox_solid::Vertex;

    use super::*;

    fn band(alpha: u8) -> Solid {
        let vertex = |position: [f32; 3], a: u8| Vertex {
            position,
            normal: [0.0; 3],
            color_bgra: [0, 192, 240, a],
            uv: [0.0; 2],
        };
        let vertices = vec![vertex([4.0, 0.0, 0.2], 0), vertex([0.0, 3.5, 1.0], alpha), vertex([-4.0, 0.0, 1.8], 0)];
        solid("CHECKPOINT_GEOMETRY_CHOPSHOP_00", vertices)
    }

    fn solid(name: &str, vertices: Vec<Vertex>) -> Solid {
        Solid {
            name: name.into(),
            name_hash: bstring_hash(name),
            version: 0,
            flags: 0,
            bounds_min: [0.0; 3],
            bounds_max: [0.0; 3],
            transform: [0.0; 16],
            num_polys: 0,
            density: 0.0,
            texture_hashes: Vec::new(),
            light_material_hashes: Vec::new(),
            markers: Vec::new(),
            vertex_buffers: Vec::new(),
            vertices,
            skin: None,
            secondary_uvs: None,
            tangents: None,
            indices: Vec::new(),
            groups: Vec::new(),
        }
    }

    #[test]
    fn a_band_keeps_its_colour_strength_and_size() {
        let shape = ring_shape(&band(63)).unwrap();
        assert!((shape.radius - 4.0).abs() < 1e-6);
        assert!((shape.top - 1.8).abs() < 1e-6);
        assert!((shape.strength - COMMON_ALPHA).abs() < 1e-6);
        assert!(shape.color[0] > shape.color[1] && shape.color[1] > shape.color[2], "amber stays amber");
        assert_eq!(shape.color[2], 0.0);
    }

    #[test]
    fn an_invisible_band_has_no_ring() {
        assert!(ring_shape(&band(0)).is_none());
        assert!(ring_shape(&solid("EMPTY", Vec::new())).is_none());
    }

    #[test]
    fn only_marker_models_are_collected() {
        let mut other = band(63);
        other.name = "CHECKPOINT_BEAM".into();
        other.name_hash = bstring_hash("CHECKPOINT_BEAM");
        let shapes = shapes(&[band(63), other]);
        assert_eq!(shapes.len(), 1);
        assert!(shapes.contains_key(&bstring_hash("CHECKPOINT_GEOMETRY_CHOPSHOP_00")));
    }

    #[test]
    fn distant_rings_fade_out_before_the_admission_range() {
        assert_eq!(smoothstep(DRAW_RANGE * FADE_START, DRAW_RANGE, 10.0), 0.0);
        assert_eq!(smoothstep(DRAW_RANGE * FADE_START, DRAW_RANGE, DRAW_RANGE), 1.0);
    }
}
