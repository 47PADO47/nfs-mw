//! Prepare the draws for a section before submitting its geometry together.
use super::*;
use blackbox_scene::solid_mesh;
impl SectionResources {
    /// Upload solids, resolving textures here first and then in `fallback`. The renderer reads each solid's
    /// vertices in place. With `keep_existing`, a solid whose name hash is already resident is skipped (the
    /// first upload wins, as the textures do).
    pub fn upload_solid_list(
        &mut self,
        renderer: &mut dyn RenderBackend,
        solids: &[Solid],
        fallback: &SectionResources,
        keep_existing: bool,
    ) {
        use super::super::local_lights::lantern;
        let sides = |hash: u32| {
            // A split lantern's glass faces the same way as the texture it masks.
            let hash = if hash == lantern::MASKED_TEXTURE { lantern::TEXTURE } else { hash };
            self.sides.get(&hash).or_else(|| fallback.sides.get(&hash)).copied()
        };
        // A split lantern owns different vertices or indices. Keep that storage alive until
        // the whole group has been handed to the renderer.
        let mut splits: Vec<_> = (0..solids.len()).map(|_| None).collect();
        let mut descriptors = Vec::with_capacity(solids.len());
        let mut sources = Vec::with_capacity(solids.len());
        for (solid, split) in solids.iter().zip(&mut splits) {
            if keep_existing && self.meshes.contains_key(&solid.name_hash) {
                continue;
            }
            if is_tunnel_shadow(&solid.name) {
                continue;
            }
            let masked_texture = match self.materials.contains_key(&lantern::TEXTURE) {
                true => self.masked_fixture_texture,
                false => fallback.masked_fixture_texture,
            };
            let original_solid = solid;
            *split = lantern::layout(&solid.name.to_ascii_uppercase())
                .filter(|_| masked_texture.is_some())
                .and_then(|layout| lantern::split_glass(solid, layout))
                .map(Box::new);
            let use_mask = split.is_some();
            let solid = split.as_deref().map_or(solid, |(solid, _)| solid);
            // Only the split glass group names the masked texture; every other group keeps its own material.
            let lookup = |hash: u32| {
                if use_mask && hash == lantern::MASKED_TEXTURE {
                    return masked_texture.map(|handle| (handle, BlendMode::Opaque));
                }
                self.materials.get(&hash).or_else(|| fallback.materials.get(&hash)).copied()
            };
            let mut normal_materials =
                super::super::materials::normal_materials(renderer, solid, &lookup, &mut self.normal_materials);
            let windows =
                super::super::materials::window_materials(renderer, solid, &lookup, &mut self.window_materials);
            for (material, window) in normal_materials.iter_mut().zip(windows) {
                if window.is_some() {
                    *material = window;
                }
            }
            if solid.name.to_ascii_uppercase().starts_with("PAN_") {
                for (material, group) in normal_materials.iter_mut().zip(&solid.groups) {
                    if group.effect_id == 0 && material.is_none() {
                        *material = Some(Shading::WorldDistant);
                    }
                }
            }
            let name = solid.name.to_ascii_uppercase();
            if name.starts_with("XS_") || name.starts_with("XO_") || name.starts_with("TRN_NEON") {
                for (material, group) in normal_materials.iter_mut().zip(&solid.groups) {
                    let Some(texture) = group.diffuse_texture(solid) else { continue };
                    if group.effect_id == 0
                        && (super::super::local_lights::city::sign(&name, texture).is_some()
                            || super::super::local_lights::roadside::warning(&name, texture).is_some())
                        && lookup(texture).is_some_and(|(_, blend)| blend == BlendMode::Opaque)
                    {
                        *material = Some(Shading::WorldEmissive);
                    }
                }
            }
            for (material, group) in normal_materials.iter_mut().zip(&solid.groups) {
                let Some(texture) = group.diffuse_texture(solid) else { continue };
                if group.effect_id == 0
                    && super::super::local_lights::shop_signs::sign(texture).is_some()
                    && lookup(texture).is_some_and(|(_, blend)| blend == BlendMode::Opaque)
                {
                    *material = Some(Shading::WorldEmissive);
                }
            }
            for (material, group) in normal_materials.iter_mut().zip(&solid.groups) {
                // Added light shows only as far as its lamps have power, so it is gone by day.
                let glowing = |(_, blend)| matches!(blend, BlendMode::Opaque | BlendMode::Additive);
                if super::super::local_lights::carbon::glows(group)
                    && group.diffuse_texture(solid).and_then(lookup).is_some_and(glowing)
                {
                    *material = Some(Shading::WorldEmissive);
                }
            }
            if night_building(&name) {
                for (material, group) in normal_materials.iter_mut().zip(&solid.groups) {
                    let opaque = group
                        .diffuse_texture(solid)
                        .and_then(lookup)
                        .is_some_and(|(_, blend)| blend == BlendMode::Opaque);
                    if material.is_none() && opaque {
                        *material = match group.effect_id {
                            0 => Some(Shading::WorldDistant),
                            3 | 5 => Some(Shading::PrelitDistant),
                            _ => None,
                        };
                    }
                }
            }
            super::super::materials::plants::route(solid, &mut normal_materials);
            if let Some((_, glass_group)) = split.as_deref() {
                normal_materials[*glass_group] = Some(Shading::WorldEmissive);
            }
            super::super::gps::arrow_material(&name, &mut normal_materials);
            let sky = solid.name.starts_with("SKY");
            let materials = super::super::materials::Lookup(&lookup, sky, normal_materials, &sides);
            let shading = shading_for(&solid.name);
            let mut draws = solid_mesh(solid, &materials, shading);
            self.parked_materials.apply(renderer, solid, &mut draws);
            if solid.vertices.is_empty() || solid.indices.is_empty() {
                continue;
            }
            descriptors.push(blackbox_gfx::MeshDesc {
                label: &solid.name,
                vertices: blackbox_scene::solid_vertices(solid),
                secondary_uvs: solid.secondary_uvs.as_deref(),
                tangents: solid.tangents.as_deref(),
                indices: &solid.indices,
                draws,
            });
            sources.push((original_solid, solid, use_mask));
        }
        let handles = renderer.create_meshes(&descriptors);
        for ((original_solid, solid, use_mask), mesh) in sources.into_iter().zip(handles) {
            if let Some(wheels) = parked::wheels(solid) {
                self.parked_wheels.insert(mesh, wheels);
            }
            let mut fixture = super::super::local_lights::Fixture::read(original_solid);
            fixture.iter_mut().for_each(|fixture| fixture.glass = use_mask);
            if !fixture.is_empty() {
                self.local_fixtures.insert(mesh, fixture.into());
            }
            let swatch = |hash: u32| self.swatches.get(&hash).or_else(|| fallback.swatches.get(&hash)).cloned();
            let fronts = super::super::local_lights::Fronts::read(original_solid, swatch);
            if !fronts.is_empty() {
                self.fronts.insert(mesh, fronts.into());
            }
            let markers = nfsmw_data::world::lights::markers(solid);
            if !markers.is_empty() {
                self.flare_markers.insert(mesh, markers.into());
            }
            let bounds = Aabb::new(solid.bounds_min, solid.bounds_max);
            self.mesh_bounds.remove(&solid.name_hash);
            if !bounds.is_empty() && bounds.min.is_finite() && bounds.max.is_finite() {
                self.mesh_bounds.insert(solid.name_hash, bounds);
            }
            let lod = LodModel { num_polys: solid.num_polys, density: solid.density };
            let traits = MeshTraits {
                shadow_overlay: solid.name.starts_with("SHD_"),
                sways: blackbox_scenery::layout::MOST_WANTED.sway.solid_sways(solid.flags),
            };
            if let Some(previous) = self.meshes.insert(solid.name_hash, (mesh, lod, traits)) {
                self.flare_markers.remove(&previous.0);
                self.local_fixtures.remove(&previous.0);
                self.fronts.remove(&previous.0);
                renderer.destroy_mesh(previous.0);
            }
        }
    }
}
