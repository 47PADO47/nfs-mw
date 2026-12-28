//! Opt-in vehicle surfaces for scenery and its rigid fragments. The section owns the
//! handles, shared across every placement and detail level, including damaged meshes.

use std::collections::HashMap;

use blackbox_gfx::{
    BlendMode, DrawRange, GlossyMaterial, GlossyMaterialHandle, GlossySurface, RenderBackend, Shading, SurfaceKind,
};
use blackbox_hash::bstring_hash;
use blackbox_solid::Solid;

const PAINT: u32 = bstring_hash("PARKED_PAINT");
const GLASS: u32 = bstring_hash("PARKED_GLASS");
const TRIM: u32 = bstring_hash("PARKED_TRIM");

fn material(tag: u32) -> Option<GlossyMaterial> {
    let actor = GlossyMaterial { background_actor: true, ..Default::default() };
    match tag {
        PAINT => Some(GlossyMaterial {
            surface: Some(GlossySurface { roughness: 0.30, coat: 0.78, kind: SurfaceKind::Coated }),
            wettable: true,
            envmap_min: 0.68,
            envmap_range: -0.56,
            envmap_power: 0.45,
            ..actor
        }),
        GLASS => Some(GlossyMaterial {
            surface: Some(GlossySurface { roughness: 0.10, coat: 0.0, kind: SurfaceKind::Glass }),
            diffuse_min: [1.0, 1.0, 1.0, 0.40],
            envmap_min: 1.4,
            envmap_range: -1.0,
            envmap_power: 0.4,
            ..actor
        }),
        TRIM => Some(GlossyMaterial {
            surface: Some(GlossySurface { roughness: 0.85, coat: 0.0, kind: SurfaceKind::Diffuse }),
            specular_min: [0.0; 3],
            envmap_min: 0.0,
            ..actor
        }),
        _ => None,
    }
}

fn bind(draw: &mut DrawRange, tag: u32, handle: GlossyMaterialHandle) {
    draw.shading = Shading::Glossy(handle);
    if tag != GLASS {
        return;
    }
    // The glass layer expects an exterior normal. Seen through the cabin, a back
    // face would clamp N.V to zero and reflect the environment at full opacity.
    draw.blend = BlendMode::AlphaBlend;
    draw.two_sided = false;
}

#[derive(Default)]
pub(super) struct ParkedMaterials(HashMap<u32, GlossyMaterialHandle>);

impl ParkedMaterials {
    pub(super) fn apply(&mut self, renderer: &mut dyn RenderBackend, solid: &Solid, draws: &mut [DrawRange]) {
        // The world lookup retains all groups. Never misassign a filtered draw.
        if solid.light_material_hashes.is_empty() || solid.groups.len() != draws.len() {
            return;
        }
        for (group, draw) in solid.groups.iter().zip(draws) {
            let Some(&tag) = solid.light_material_hashes.get(usize::from(group.light_material)) else {
                continue;
            };
            if draw.texture.is_none() {
                continue;
            }
            let Some(desc) = material(tag) else { continue };
            let handle = self.0.entry(tag).or_insert_with(|| renderer.create_glossy_material(&desc));
            bind(draw, tag, *handle);
        }
    }

    pub(super) fn release(&mut self, renderer: &mut dyn RenderBackend) {
        for (_, handle) in self.0.drain() {
            renderer.destroy_glossy_material(handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_outward_glass_faces_reflect_across_the_cabin() {
        let original = DrawRange {
            first_index: 0,
            index_count: 3,
            base_vertex: 0,
            texture: Some(blackbox_gfx::TextureHandle::from_raw(1)),
            blend: BlendMode::Opaque,
            shading: Shading::World,
            two_sided: true,
        };
        let handle = GlossyMaterialHandle::from_raw(1);
        for tag in [GLASS, TRIM, PAINT] {
            let mut draw = original;
            bind(&mut draw, tag, handle);
            assert_eq!(draw.shading, Shading::Glossy(handle));
            assert_eq!(draw.two_sided, tag != GLASS);
            assert_eq!(draw.blend == BlendMode::AlphaBlend, tag == GLASS);
        }
    }

    #[test]
    fn only_explicit_vehicle_layers_receive_the_shared_rig() {
        assert!(material(bstring_hash("WINDSHIELD")).is_none());
        assert!(material(0).is_none());
        for tag in [PAINT, GLASS, TRIM] {
            let m = material(tag).unwrap();
            assert!(m.background_actor);
            assert_eq!(m.wettable, tag == PAINT);
        }
        let pane = material(GLASS).unwrap();
        assert_eq!(pane.surface.unwrap().kind, SurfaceKind::Glass);
        assert!((0.0..1.0).contains(&pane.diffuse_min[3]));
        assert_eq!(material(TRIM).unwrap().envmap_min, 0.0);
    }
}
