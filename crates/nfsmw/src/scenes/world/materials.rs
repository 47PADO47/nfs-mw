//! PC shading-group effect routing; see `docs/specs/world-material-routing.md`.

#[cfg(test)]
mod toll_scene_tests;

use blackbox_gfx::{
    BlendMode, NormalMaterialDesc, NormalMaterialHandle, NormalModel, RenderBackend, Shading, TextureHandle,
};
use blackbox_scene::{MaterialLookup, Sidedness};
use blackbox_solid::Solid;
use std::collections::HashMap;

/// The materials of one solid: the textures, whether it is a sky, the per-group routed shading, and which faces each
/// texture draws.
pub(crate) struct Lookup<F, S>(pub F, pub bool, pub Vec<Option<Shading>>, pub S);

impl<F, S> MaterialLookup for Lookup<F, S>
where
    F: Fn(u32) -> Option<(TextureHandle, BlendMode)>,
    S: Fn(u32) -> Option<Sidedness>,
{
    fn material(&self, hash: u32) -> Option<(TextureHandle, BlendMode)> {
        self.0(hash)
    }

    /// Sky domes are seen from inside and keep both faces; other groups follow their texture.
    fn two_sided(&self, hash: u32, effect: u32) -> bool {
        if self.1 {
            return true;
        }
        self.3(hash).is_none_or(|s| s.draws_both(crate::scenes::culling::culls_blended(effect)))
    }

    fn group_shading(&self, index: usize) -> Option<Shading> {
        self.2.get(index).copied().flatten()
    }

    fn effect_shading(&self, effect: u32) -> Option<Shading> {
        // Sky reconstruction owns these solids, including the legacy layers whose
        // groups use ordinary world effects. Do not light the entire sky as scenery.
        if self.1 {
            return None;
        }
        match effect {
            0 => Some(Shading::World),
            6 => Some(Shading::Tree),
            8 => Some(Shading::WorldNoFog),
            17 => Some(Shading::WorldPrelit),
            // Normal-mapped/reflected surfaces need their extra vertex and texture inputs.
            // Leave these and unknown effect IDs on the caller's documented fallback.
            _ => None,
        }
    }
}

#[cfg(test)]
mod gpu_install_tests;
#[cfg(test)]
mod installed_surface_tests;
pub(super) mod plants;
mod rain_finish;
pub(crate) mod road_surface;
mod signs;
pub(crate) mod surface_finish;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod toll_animation_tests;
pub(super) mod variation;
mod windows;
pub(super) use windows::window_materials;

/// The authored inputs, the enhanced dry finish, and the road surface with whose road it is.
type NormalKey =
    (NormalModel, [TextureHandle; 3], surface_finish::Finish, (blackbox_gfx::RoadSurface, blackbox_gfx::RoadTraits));

/// The resident normal materials.
pub(crate) type NormalMaterials = HashMap<NormalKey, NormalMaterialHandle>;

/// Resolve the verified family only when all required resident inputs exist.
/// Backend rejection leaves the ordinary per-group legacy fallback in place.
pub(crate) fn normal_materials(
    renderer: &mut dyn RenderBackend,
    solid: &Solid,
    lookup: &impl Fn(u32) -> Option<(TextureHandle, BlendMode)>,
    cache: &mut NormalMaterials,
) -> Vec<Option<Shading>> {
    solid
        .groups
        .iter()
        .map(|group| {
            if !matches!(group.effect_id, 1 | 3) || solid.name.starts_with("SKY") {
                return None;
            }
            // The vertices with a tangent are this game's of 60 bytes and Carbon's of 52.
            let buffer = solid.vertex_buffers.get(group.vertex_buffer as usize)?;
            if !matches!(buffer.stride, 52 | 60)
                || solid.tangents.as_ref().is_none_or(|t| t.len() < solid.vertices.len())
            {
                return None;
            }
            let textures: Option<Vec<TextureHandle>> = [0, 1, 3]
                .into_iter()
                .map(|slot| {
                    let hash = solid.texture_hashes.get(usize::from(group.texture_slots[slot]))?;
                    lookup(*hash).map(|m| m.0)
                })
                .collect();
            let mut textures: [TextureHandle; 3] = textures?.try_into().ok()?;
            let diffuse = *solid.texture_hashes.get(usize::from(group.texture_slots[0]))?;
            // A road strip's own shine map, when its replacement names one (`road_surface::shine_for`).
            if let Some(shine) = road_surface::shine_for(diffuse).and_then(lookup) {
                textures[2] = shine.0;
            }
            let model = match group.effect_id {
                1 => NormalModel::Reflective,
                _ => NormalModel::Bump,
            };
            let (surface, road) = road_surface::for_diffuse(diffuse);
            let finish = surface_finish::Finish::of(diffuse, surface, road);
            let key = (model, textures, finish, (surface, road));
            if let Some(handle) = cache.get(&key) {
                return Some(Shading::WorldNormal(*handle));
            }
            let handle = renderer.create_normal_material(&NormalMaterialDesc {
                model,
                diffuse: textures[0],
                normal: textures[1],
                specular: textures[2],
                reflection: None,
                roughness: Some(finish.roughness()),
                uv_offset: [0.0; 2],
                surface,
                road,
            })?;
            cache.insert(key, handle);
            Some(Shading::WorldNormal(handle))
        })
        .collect()
}
