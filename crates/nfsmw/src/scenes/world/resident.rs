//! A section's GPU resources and placed instances.

use std::collections::HashMap;

use blackbox_gfx::{BlendMode, InstanceKey, MeshHandle, RenderBackend, Shading, TextureHandle};
use blackbox_scene::{Aabb, Sidedness, blend_mode, solid_mesh, upload_solid_mesh, upload_texture_predecoded_mips};
use blackbox_scenery::LodModel;
use blackbox_solid::Solid;
use glam::Mat4;
use nfsmw_data::world::{PropShape, SectionData};
use std::sync::Arc;

use super::texture_stream::TextureStream;
mod cull;
mod prepare;
mod reflections;
mod shadow_policy;
mod streamed;
pub(super) use cull::{CullEntry, CullTile, TileCull};
pub(super) use prepare::{keep_prepared, model_spans, resolve_placed, take_prepared, take_spans, worker_hook};
pub(super) use reflections::{ReflectionPlaced, resolve_reflections};
#[cfg(test)]
mod group_tests;
#[cfg(test)]
pub(super) mod mesh_lifetime_tests;
pub(super) mod parked;
mod parked_materials;

/// One placed scenery object: up to four LOD meshes, chosen per frame
/// (`docs/specs/scenery-lod.md`).
#[derive(Clone)]
pub struct Placed {
    pub lods: [Option<MeshHandle>; 4],
    /// The slot-0 solid's polygon count and density, for the LOD choice.
    pub detailed: Option<LodModel>,
    pub transform: Mat4,
    /// World-space bounds (from the scenery instance).
    pub bounds: Aabb,
    /// `SceneryInfo::radius`.
    pub radius: f32,
    pub flags: u32,
    /// The scenery group that hides this instance, or 0. A grouped instance is kept while hidden and drawn only
    /// once its group is enabled (`visibility.rs`).
    pub group: u16,
    /// The collision of this scenery object, if the track has bounds for it.
    pub prop: Option<Arc<PropShape>>,
    /// The id the prop world gave it (0 until the tile is registered).
    pub prop_id: u32,
    /// Its name for the renderer, from the tile and its place in the tile's list (see [`super::keys`]).
    pub key: InstanceKey,
    /// Authored shadow-only scenery, identified in this game's asset names.
    pub original_shadow: bool,
    /// Physical sun occluder; independent of background colour placement.
    pub casts_sun_shadow: bool,
    /// Original physics pose and stable identity, when this instance has a spawner.
    pub spawner: Option<blackbox_scenery::ObjectSpawner>,
    pub parts: Option<Arc<super::props::scenery::ModelParts>>,
    /// The lamp head of a real traffic light (`ai/signal_props.rs`), or `None` for other objects.
    pub signal: Option<super::ai::signal_props::SignalHead>,
    /// Bit `i` set: the mesh of LOD slot `i` sways in the player views (`docs/specs/scenery-sway.md`).
    pub sway_lods: u8,
}

impl Placed {
    /// Whether its mesh is wound the other way round than its transform says: a mirrored copy with the mirror in its
    /// vertices ([`blackbox_gfx::Instance::flip_winding`]).
    pub fn flip_winding(&self) -> bool {
        crate::scenes::culling::flip_winding(self.flags, &self.transform)
    }
}

#[cfg(test)]
impl Placed {
    /// A placed object with collision only, for tests.
    pub fn prop_only(transform: Mat4, shape: Arc<PropShape>) -> Self {
        let at = transform.transform_point3(glam::Vec3::ZERO);
        Self {
            group: 0,
            lods: [None; 4],
            detailed: None,
            transform,
            bounds: Aabb::new((at - 1.0).to_array(), (at + 1.0).to_array()),
            radius: 1.0,
            flags: 0,
            prop: Some(shape),
            prop_id: 0,
            key: InstanceKey::TRANSIENT,
            original_shadow: false,
            casts_sun_shadow: true,
            spawner: None,
            parts: None,
            signal: None,
            sway_lods: 0,
        }
    }
}

/// What placement needs to know of an uploaded solid besides its LOD inputs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct MeshTraits {
    /// Authored shadow-overlay art (`SHD_` solids).
    pub shadow_overlay: bool,
    /// The solid sways in the wind (`docs/specs/scenery-sway.md`).
    pub sways: bool,
}

/// Textures and meshes of a section, by name hash.
#[derive(Default)]
pub struct SectionResources {
    pub(super) emitters: Vec<nfsmw_data::world::emitter_placements::Placement>,
    pub(super) texture_discard: u32,
    /// Authored road-view placements; never mixed into the player or shadow feed.
    pub(super) reflection_placed: Vec<ReflectionPlaced>,
    /// The cull data of `reflection_placed`, built on the first road-view sweep after the list is final
    /// (`wet_reflections/cull.rs`).
    pub(super) reflection_cull: std::cell::OnceCell<super::wet_reflections::cull::RoadCull>,
    pub(super) normal_materials: super::materials::NormalMaterials,
    parked_materials: parked_materials::ParkedMaterials,
    parked_wheels: HashMap<MeshHandle, [glam::Vec3; 4]>,
    pub(super) window_materials: HashMap<[TextureHandle; 2], blackbox_gfx::WindowMaterialHandle>,
    pub materials: HashMap<u32, (TextureHandle, BlendMode)>,
    masked_fixture_texture: Option<TextureHandle>,
    /// Which faces the surfaces of each texture in `materials` draw.
    pub(super) sides: HashMap<u32, Sidedness>,
    pub meshes: HashMap<u32, (MeshHandle, LodModel, MeshTraits)>,
    /// Authored environment lights owned by the same lifetime as their model mesh.
    pub(super) flare_markers: HashMap<MeshHandle, Arc<[nfsmw_data::world::lights::Marker]>>,
    pub(super) local_fixtures: HashMap<MeshHandle, Arc<[super::local_lights::Fixture]>>,
    /// The placed objects of this tile (or of the shared sets) that carry local-light fixtures, built on the first
    /// light scan after the list is final (`residency/lights.rs`).
    pub(super) fixture_places: std::cell::OnceCell<Vec<super::local_lights::FixturePlace>>,
    pub(super) mesh_bounds: HashMap<u32, Aabb>,
    /// Animated textures defined here; frames may live here or in the shared sets.
    pub anims: Vec<blackbox_tpk::TextureAnim>,
    pub(super) scrolls: Vec<blackbox_tpk::TextureScroll>,
    /// The enhanced ring shapes of the shared activity marker models, by model name hash (`effects/entry_rings.rs`).
    pub(in crate::scenes::world) marker_shapes: HashMap<u32, super::effects::entry_rings::RingShape>,
    /// The cull data of the `Placed` list the residency keeps beside these resources, built on the first sweep after
    /// the list is final (`cull.rs`).
    pub(super) cull: std::cell::OnceCell<TileCull>,
    /// The frame (its texture hash) each animation in `anims` was last redirected to, so a frame that is still
    /// showing costs no renderer call. Filled by `animate`.
    shown_frames: std::cell::RefCell<Vec<Option<u32>>>,
    /// The textures here that have their finest levels only near the camera; the shared sets' own (`texture_stream.rs`).
    pub(super) stream: TextureStream,
    /// Where the objects here wear textures of the shared sets' stream.
    pub(super) texture_uses: Vec<super::texture_stream::Use>,
    /// How far the textures stretch over the models here, by model; kept for the shared sets, whose models the tiles place.
    pub(super) spans: HashMap<u32, Arc<[super::texture_stream::TexelSpan]>>,
}

impl SectionResources {
    pub(super) fn with_texture_detail(texture_discard: u32) -> Self {
        Self { texture_discard, ..Default::default() }
    }

    /// Upload textures whose hash is not resident yet. `decoded` is, per texture, the RGBA8 a loader thread made
    /// (`SectionData::decoded`); it is empty when none were made.
    #[cfg(test)]
    pub fn upload_texture_list(
        &mut self,
        renderer: &mut dyn RenderBackend,
        textures: &[blackbox_tpk::Texture],
        decoded: &[Option<Vec<u8>>],
    ) {
        self.upload_coarse_list(renderer, textures, decoded, |_| 0);
    }

    /// The same for textures that may have come without some of their finest levels; `missing` says by name hash how many.
    fn upload_coarse_list(
        &mut self,
        renderer: &mut dyn RenderBackend,
        textures: &[blackbox_tpk::Texture],
        decoded: &[Option<Vec<u8>>],
        missing: impl Fn(u32) -> u32,
    ) {
        for (i, t) in textures.iter().enumerate() {
            if self.materials.contains_key(&t.name_hash) {
                continue;
            }
            let pixels = decoded.get(i).and_then(Option::as_deref);
            let discard = match t.name.starts_with("SKY") {
                true => 0,
                false => self.texture_discard.saturating_sub(missing(t.name_hash)),
            };
            if let Some(handle) = upload_texture_predecoded_mips(renderer, t, pixels, discard) {
                // Split even with street lights off: emission power, not the material, switches the glass, so
                // turning street lights or the day/night cycle on later lights already-resident lanterns.
                if self.masked_fixture_texture.is_none() {
                    self.masked_fixture_texture = super::local_lights::lantern::upload(renderer, t, pixels, discard);
                }
                if let Some(variation) = super::materials::variation::of_upload(&t.name, blend_mode(Some(t))) {
                    renderer.set_texture_variation(handle, variation);
                }
                if t.name == "ROAD_STUD_OPTICS" {
                    renderer.set_texture_retroreflective(handle);
                }
                self.materials.insert(t.name_hash, (handle, blend_mode(Some(t))));
                self.sides.insert(t.name_hash, Sidedness::of(Some(t)));
            }
        }
    }

    /// Upload solids, resolving textures here first and then in `fallback` (the shared sets).
    pub fn upload_meshes(&mut self, renderer: &mut dyn RenderBackend, data: &SectionData, fallback: &SectionResources) {
        self.upload_solid_list(renderer, &data.solids, fallback, false);
    }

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
        use super::local_lights::lantern;
        let sides = |hash: u32| {
            // A split lantern's glass faces the same way as the texture it masks.
            let hash = if hash == lantern::MASKED_TEXTURE { lantern::TEXTURE } else { hash };
            self.sides.get(&hash).or_else(|| fallback.sides.get(&hash)).copied()
        };
        let mut meshes = Vec::new();
        for solid in solids {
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
            let split = lantern::layout(&solid.name.to_ascii_uppercase())
                .filter(|_| masked_texture.is_some())
                .and_then(|layout| lantern::split_glass(solid, layout));
            let use_mask = split.is_some();
            let solid = split.as_ref().map_or(solid, |(solid, _)| solid);
            // Only the split glass group names the masked texture; every other group keeps its own material.
            let lookup = |hash: u32| {
                if use_mask && hash == lantern::MASKED_TEXTURE {
                    return masked_texture.map(|handle| (handle, BlendMode::Opaque));
                }
                self.materials.get(&hash).or_else(|| fallback.materials.get(&hash)).copied()
            };
            let mut normal_materials =
                super::materials::normal_materials(renderer, solid, &lookup, &mut self.normal_materials);
            let windows = super::materials::window_materials(renderer, solid, &lookup, &mut self.window_materials);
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
                        && (super::local_lights::city::sign(&name, texture).is_some()
                            || super::local_lights::roadside::warning(&name, texture).is_some())
                        && lookup(texture).is_some_and(|(_, blend)| blend == BlendMode::Opaque)
                    {
                        *material = Some(Shading::WorldEmissive);
                    }
                }
            }
            for (material, group) in normal_materials.iter_mut().zip(&solid.groups) {
                // Added light shows only as far as its lamps have power, so it is gone by day.
                let glowing = |(_, blend)| matches!(blend, BlendMode::Opaque | BlendMode::Additive);
                if super::local_lights::carbon::glows(group)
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
            super::materials::plants::route(solid, &mut normal_materials);
            if let Some((_, glass_group)) = &split {
                normal_materials[*glass_group] = Some(Shading::WorldEmissive);
            }
            super::gps::arrow_material(&name, &mut normal_materials);
            let sky = solid.name.starts_with("SKY");
            let materials = super::materials::Lookup(&lookup, sky, normal_materials, &sides);
            let shading = shading_for(&solid.name);
            let mut draws = solid_mesh(solid, &materials, shading);
            self.parked_materials.apply(renderer, solid, &mut draws);
            if let Some(mesh) = upload_solid_mesh(renderer, solid, draws) {
                if let Some(wheels) = parked::wheels(solid) {
                    self.parked_wheels.insert(mesh, wheels);
                }
                let mut fixture = super::local_lights::Fixture::read(original_solid);
                fixture.iter_mut().for_each(|fixture| fixture.glass = use_mask);
                if !fixture.is_empty() {
                    self.local_fixtures.insert(mesh, fixture.into());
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
                meshes.push((solid.name_hash, (mesh, lod, traits)));
            }
        }
        for (hash, mesh) in meshes {
            if let Some(previous) = self.meshes.insert(hash, mesh) {
                self.flare_markers.remove(&previous.0);
                self.local_fixtures.remove(&previous.0);
                renderer.destroy_mesh(previous.0);
            }
        }
    }

    /// Show each animation's current frame (`seconds` since the scene started). An animation whose frame has not
    /// changed since the last call is left alone.
    pub fn animate(&self, renderer: &mut dyn RenderBackend, seconds: f32, fallback: &SectionResources) {
        let texture = |hash: u32| self.materials.get(&hash).or_else(|| fallback.materials.get(&hash)).map(|m| m.0);
        for scroll in &self.scrolls {
            if let Some(handle) = texture(scroll.name_hash) {
                renderer.set_texture_uv_offset(handle, scroll.offset(seconds));
            }
        }
        let mut shown = self.shown_frames.borrow_mut();
        shown.resize(self.anims.len(), None);
        for (anim, shown) in self.anims.iter().zip(shown.iter_mut()) {
            let Some(frame) = anim.frame_at(seconds) else { continue };
            if *shown == Some(frame) {
                continue;
            }
            if let (Some(base), Some(to)) = (texture(anim.name_hash), texture(frame)) {
                renderer.redirect_texture(base, Some(to));
                *shown = Some(frame);
            }
        }
    }

    /// The model called `hash` for what stands in section `section`: its own, else the shared one, and of those the one its city has
    /// for itself (`city = ...` in a mod's replacement set).
    pub fn mesh_in(
        &self,
        section: usize,
        hash: u32,
        fallback: &SectionResources,
    ) -> Option<(MeshHandle, LodModel, MeshTraits)> {
        let hash = self.key_in(section, hash, fallback);
        self.meshes.get(&hash).or_else(|| fallback.meshes.get(&hash)).copied()
    }

    /// The hash that model is kept by.
    pub fn key_in(&self, section: usize, hash: u32, fallback: &SectionResources) -> u32 {
        let kept = |hash: &u32| self.meshes.contains_key(hash) || fallback.meshes.contains_key(hash);
        crate::modding::content::replace::mesh_key(section, hash).filter(kept).unwrap_or(hash)
    }

    /// Forget what was worked out from the list of placed objects, because the list changed.
    pub(super) fn forget_places(&mut self) {
        self.cull.take();
        self.reflection_cull.take();
        self.fixture_places.take();
    }

    /// Free a mesh that was taken out of `meshes`, and what is known of it.
    pub(super) fn free_mesh(&mut self, renderer: &mut dyn RenderBackend, mesh: MeshHandle) {
        self.flare_markers.remove(&mesh);
        self.local_fixtures.remove(&mesh);
        self.parked_wheels.remove(&mesh);
        renderer.destroy_mesh(mesh);
    }

    pub(super) fn release_normal_materials(&mut self, renderer: &mut dyn RenderBackend) {
        self.parked_materials.release(renderer);
        for material in self.normal_materials.drain().map(|(_, handle)| handle) {
            renderer.destroy_normal_material(material);
        }
        for material in self.window_materials.drain().map(|(_, handle)| handle) {
            renderer.destroy_window_material(material);
        }
    }

    pub fn release(mut self, renderer: &mut dyn RenderBackend) {
        self.stream.release(renderer);
        if let Some(texture) = self.masked_fixture_texture {
            renderer.destroy_texture(texture);
        }
        for (mesh, _, _) in self.meshes.into_values() {
            renderer.destroy_mesh(mesh);
        }
        self.parked_materials.release(renderer);
        for material in self.normal_materials.into_values() {
            renderer.destroy_normal_material(material);
        }
        for material in self.window_materials.into_values() {
            renderer.destroy_window_material(material);
        }
        for (texture, _) in self.materials.into_values() {
            renderer.destroy_texture(texture);
        }
    }
}

/// Sky domes (`SKYDOME`, `SKYDOME_XENON`, `SKY_SPECULAR`) are world-space models
/// around the whole map; they draw without fog.
fn shading_for(solid_name: &str) -> Shading {
    if solid_name.starts_with("SKY") { Shading::Sky } else { Shading::Prelit }
}

/// Night response for the inspected highway and downtown building families.
fn night_building(name: &str) -> bool {
    if name.starts_with("XB_HAPARTMENT") || name.starts_with("XB_BEACHHOTEL") || name.starts_with("XB_CITYTOWER") {
        return true;
    }
    name.strip_prefix("XB_CITYMODERN")
        .is_some_and(|suffix| suffix.as_bytes().get(..2).is_some_and(|digits| digits.iter().all(u8::is_ascii_digit)))
}

/// Scenery we can't draw correctly yet: `SKY_SPECULAR`, a sky layer textured
/// `SKY_REFSKYSPECULARB` that darkens the whole dome in the player view (apparently for reflections).
const SKIPPED_MODELS: &[&str] = &["SKY_SPECULAR"];

/// Tunnel shadow solids (`SHADOW_TUNNELWALLB01_*`, `SHADOW_TUNNELROOFA01`). Their copy-mode textures
/// decode to opaque near-black, not to a shadow alpha, so drawn they blank out whole tunnel walls.
/// They are skipped until the game's shadow blend is decoded.
fn is_tunnel_shadow(solid_name: &str) -> bool {
    solid_name.starts_with("SHADOW_")
}

/// The scenery group that keeps a hidden instance: its group when `hidden` and a group lists its override, else 0.
/// A visible instance is never tagged, so a group only brings back what it hides.
fn hidden_group(hidden: bool, override_index: Option<u32>, groups: &HashMap<u16, u16>) -> u16 {
    if !hidden {
        return 0;
    }
    override_index
        .and_then(|index| u16::try_from(index).ok())
        .and_then(|index| groups.get(&index).copied())
        .unwrap_or(0)
}

/// Turn a section's scenery into placed meshes, dropping instances the player
/// view excludes (`docs/specs/scenery-visibility.md`). An instance the player view
/// excludes but a scenery group lists is kept, tagged with the group's number.
/// `groups` maps a global override index to its group number (`WorldIndex::override_groups`).
///
/// The residency does this in two steps so a loader thread can do the first (`prepare.rs`); this runs both.
#[cfg(test)]
pub fn place(
    data: &SectionData,
    own: &SectionResources,
    shared: &SectionResources,
    props: &nfsmw_data::world::PropCatalog,
    groups: &HashMap<u16, u16>,
) -> (Vec<Placed>, usize) {
    resolve_placed(&prepare::prepare(data, props, groups).placed, own, shared)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnel_shadow_solids_are_not_uploaded_but_other_overlays_are() {
        assert!(is_tunnel_shadow("SHADOW_TUNNELWALLB01_DEINST1_I4"));
        assert!(is_tunnel_shadow("SHADOW_TUNNELROOFA01"));
        assert!(!is_tunnel_shadow("SHD_CP_BE_ROAD_A_02A"));
        assert!(!is_tunnel_shadow("TRN_CT_Road_Highway4_XX"));
    }
}
