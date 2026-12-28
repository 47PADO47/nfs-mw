//! How many metres of a model one repeat of each of its textures covers.

use blackbox_solid::{ShadingGroup, Solid};
use glam::Vec3;

use crate::scenes::world::materials::road_surface;

/// The metres one repeat of texture `texture` covers across and down.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TexelSpan {
    pub texture: u32,
    pub metres: [f32; 2],
}

/// The textures of `solid`, each with the widest span any of its materials gives it.
pub fn spans(solid: &Solid) -> Vec<TexelSpan> {
    let mut found: Vec<TexelSpan> = Vec::new();
    for group in &solid.groups {
        let Some(metres) = group_span(solid, group) else { continue };
        let own = group.texture_slots.iter().filter_map(|&slot| solid.texture_hashes.get(usize::from(slot)).copied());
        // A road strip's replacement may bring a shine map the model does not name.
        let shine = group.diffuse_texture(solid).and_then(road_surface::shine_for);
        for texture in own.chain(shine) {
            match found.iter_mut().find(|span| span.texture == texture) {
                Some(span) => {
                    span.metres = [span.metres[0].max(metres[0]), span.metres[1].max(metres[1])];
                }
                None => found.push(TexelSpan { texture, metres }),
            }
        }
    }
    found
}

/// The mean over the group's triangles, by area. `None` when no triangle has both an area and a texture on it.
fn group_span(solid: &Solid, group: &ShadingGroup) -> Option<[f32; 2]> {
    let first = group.first_index as usize;
    let indices = solid.indices.get(first..first + group.num_indices as usize)?;
    let vertex = |index: u16| solid.vertices.get(group.base_vertex as usize + usize::from(index));
    let (mut total, mut across, mut down) = (0.0_f32, 0.0_f32, 0.0_f32);
    for &[a, b, c] in indices.as_chunks::<3>().0 {
        let (Some(a), Some(b), Some(c)) = (vertex(a), vertex(b), vertex(c)) else { continue };
        let origin = Vec3::from(a.position);
        let (e1, e2) = (Vec3::from(b.position) - origin, Vec3::from(c.position) - origin);
        let [u1, v1] = [b.uv[0] - a.uv[0], b.uv[1] - a.uv[1]];
        let [u2, v2] = [c.uv[0] - a.uv[0], c.uv[1] - a.uv[1]];
        let area = e1.cross(e2).length();
        let turn = u1 * v2 - u2 * v1;
        let along_u = (e1 * v2 - e2 * v1).length() / turn.abs();
        let along_v = (e2 * u1 - e1 * u2).length() / turn.abs();
        if !(area > 0.0 && along_u.is_finite() && along_v.is_finite()) {
            continue;
        }
        total += area;
        across += area * along_u;
        down += area * along_v;
    }
    (total > 0.0).then_some([across / total, down / total])
}
