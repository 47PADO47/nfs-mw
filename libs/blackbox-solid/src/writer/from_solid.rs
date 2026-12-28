//! Turning a parsed [`Solid`] back into a source, to rewrite or edit it.

use std::collections::HashMap;
use std::ops::Range;

use super::error::WriteError;
use super::mesh::TANGENT_VERTEX_STRIDE;
use super::source::{GroupSource, SolidSource};
use crate::layout::V16;
use crate::{BASE_VERTEX_STRIDE, ShadingGroup, Solid};

impl SolidSource {
    /// The source that writes `solid` back. The group vertices are cut out of the solid's vertex list and the indices
    /// are made relative to them again. Material names are not part of a parsed [`Solid`], so they come out as `None`.
    ///
    /// Fails for a solid this writer cannot produce: one without shading groups, a skinned one, one with a vertex buffer
    /// that is neither the plain 36-byte one nor the 60-byte one of a tangent effect (the extra channels would be lost),
    /// one with a second UV set that differs from the first, or one with groups whose indices leave their own vertices.
    pub fn from_solid(solid: &Solid) -> Result<Self, WriteError> {
        let unsupported = |reason| WriteError::Unsupported { solid: solid.name.clone(), reason };
        if solid.groups.is_empty() {
            return Err(unsupported("it has no shading groups"));
        }
        if solid.skin.is_some() {
            return Err(unsupported("it is skinned"));
        }
        // Vertices of each buffer already given to an earlier group.
        let mut used: HashMap<u32, usize> = HashMap::new();
        let mut groups = Vec::with_capacity(solid.groups.len());
        for g in &solid.groups {
            let count = g.num_vertices as usize;
            let before = used.entry(g.vertex_buffer).or_default();
            let start = g.base_vertex as usize + *before;
            *before += count;
            let first = g.first_index as usize;
            let (Some(vertices), Some(stored)) =
                (solid.vertices.get(start..start + count), solid.indices.get(first..first + g.num_indices as usize))
            else {
                return Err(unsupported("a group reaches outside the vertices or indices"));
            };
            let tangents = tangents_of(solid, g, start..start + count).map_err(unsupported)?;
            let skipped = start - g.base_vertex as usize;
            let mut indices = Vec::with_capacity(stored.len());
            for &i in stored {
                let Some(own) = usize::from(i).checked_sub(skipped).filter(|&own| own < count) else {
                    return Err(unsupported("a group has indices outside its own vertices"));
                };
                indices.push(own as u16);
            }
            groups.push(GroupSource {
                texture_slots: g.texture_slots,
                light_material: g.light_material,
                effect_id: g.effect_id,
                flags: g.flags,
                material_name: None,
                bounds: Some((g.bounds_min, g.bounds_max)),
                vertices: vertices.to_vec(),
                tangents,
                indices,
            });
        }
        Ok(Self {
            name: solid.name.clone(),
            flags: solid.flags,
            bounds_min: solid.bounds_min,
            bounds_max: solid.bounds_max,
            transform: solid.transform,
            density: Some(solid.density),
            polygon_count: Some(solid.num_polys),
            texture_hashes: solid.texture_hashes.clone(),
            light_material_hashes: solid.light_material_hashes.clone(),
            markers: solid.markers.clone(),
            groups,
        })
    }
}

/// The tangents of a group's `vertices` (a range of the solid's list), empty for a group with plain 36-byte ones. Fails
/// with the reason when the group's buffer holds something the writer would lose.
fn tangents_of(solid: &Solid, group: &ShadingGroup, vertices: Range<usize>) -> Result<Vec<[f32; 4]>, &'static str> {
    let stride = solid.vertex_buffers.get(group.vertex_buffer as usize).map(|b| b.stride);
    if stride == Some(BASE_VERTEX_STRIDE) {
        return Ok(Vec::new());
    }
    if stride != Some(TANGENT_VERTEX_STRIDE) || !V16.tangents.effects.contains(&group.effect_id) {
        return Err("it has a vertex buffer of a layout that cannot be written");
    }
    let Some(tangents) = solid.tangents.as_ref().and_then(|all| all.get(vertices.clone())) else {
        return Err("a group of a tangent effect has no tangents");
    };
    if vertices.into_iter().any(|v| solid.secondary_uv(v) != solid.vertices[v].uv) {
        return Err("it has a second UV set of its own");
    }
    Ok(tangents.to_vec())
}
