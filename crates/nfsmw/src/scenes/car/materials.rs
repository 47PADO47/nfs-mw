//! Car textures and shading materials on the GPU, looked up through the car's texture swaps
//! and its paint. With simple car shading no glossy material or light rig is created at all and the
//! solids keep the renderer's single-light shading.

use std::collections::{HashMap, HashSet};

use blackbox_gfx::{
    BlendMode, GlossyMaterial, GlossyMaterialHandle, GlossyModel, GlossySurface, RenderBackend, Shading, SurfaceKind,
    TextureHandle,
};
use blackbox_scene::{MaterialLookup, Sidedness, blend_mode, upload_texture};
use glam::Vec3;
use nfsmw_data::car::{CARSKIN, CarModel, TextureSwaps};

use super::lighting;
use super::shading::{glossy_material, original_material};
use crate::settings::CarShading;

const WINDSHIELD: u32 = blackbox_hash::bstring_hash("WINDSHIELD");
const PLATE: u32 = blackbox_hash::bstring_hash("LICENSEPLATE");

/// The hemispheric ambient floor of a converted bike's materials (Custom and original shading)
/// (docs/formats/ride6-materials.md, "Panels that face away from the lights"): the rig's fill colours, spread over the sphere.
/// A choice, tuned on the offscreen renders of five bikes; the stock cars take none.
const BIKE_AMBIENT_FLOOR: f32 = 1.2;

fn lamp_surface_allowed(name: &str) -> bool {
    !name.contains("HEADLIGHT_GLASS") && !name.contains("BRAKELIGHT_GLASS")
}

mod kept;
use kept::{Kept, Skin};

#[cfg(test)]
#[path = "materials/traffic_tests.rs"]
mod traffic_tests;

pub struct CarMaterials {
    uploaded: HashMap<u32, (TextureHandle, BlendMode)>,
    /// The vinyl over the paint, which all paint surfaces of `uploaded` share.
    skin: Option<Skin>,
    /// Which faces each texture's surfaces draw, by name hash.
    sides: HashMap<u32, Sidedness>,
    /// The shading materials made for the car, with what each was made from. None with simple shading.
    glossy: HashMap<Slot, (GlossyMaterial, GlossyMaterialHandle)>,
    /// The light material that stands in for `CARSKIN`.
    paint: Option<u32>,
    vinyl_skins: HashSet<u32>,
    window_tint: Option<u32>,
}

/// What a shading material of the car is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
enum Slot {
    /// The light material of this name hash.
    Authored(u32),
    /// Light materials the car tables do not know.
    Fallback,
    /// The paint under a vinyl whose coverage the skin carries.
    Vinyl,
    /// The same light materials on a lit lamp and on a lit brake lamp.
    Lamp(Option<u32>),
    Brake(Option<u32>),
    Running,
    Plate,
}

impl CarMaterials {
    /// Upload the car's textures and, for glossy shading, its light materials, lighting the rig by a sun
    /// that is in direction `to_sun` from the car.
    pub fn upload(renderer: &mut dyn RenderBackend, model: &CarModel, shading: CarShading, to_sun: Vec3) -> Self {
        Self::upload_with_background_policy(renderer, model, shading, to_sun, false)
    }

    pub fn upload_with_background_policy(
        renderer: &mut dyn RenderBackend,
        model: &CarModel,
        shading: CarShading,
        to_sun: Vec3,
        background_actor: bool,
    ) -> Self {
        Self::upload_over(renderer, model, shading, to_sun, background_actor, Kept::default())
    }

    /// The materials of `model` in place of these, which were made for `shown`: what the two have in common keeps its
    /// handle, the rest of these is freed.
    pub(super) fn redress(
        self,
        renderer: &mut dyn RenderBackend,
        shown: &CarModel,
        model: &CarModel,
        shading: CarShading,
        to_sun: Vec3,
    ) -> Self {
        Self::upload_over(renderer, model, shading, to_sun, false, Kept::new(self, shown))
    }

    fn upload_over(
        renderer: &mut dyn RenderBackend,
        model: &CarModel,
        shading: CarShading,
        to_sun: Vec3,
        background_actor: bool,
        mut kept: Kept,
    ) -> Self {
        let lab = crate::modding::finish_lab();
        let body = model.finishes.body.filter(|_| lab).map(super::paint_surface::finish_surface);
        let overlay = model.finishes.vinyl.filter(|_| lab).map(super::paint_surface::finish_surface);
        let satin = matches!(shading, CarShading::Glossy | CarShading::GlossyLamps)
            && model.paintable
            && (overlay.is_some()
                || (body.is_none() && model.paint.as_ref().is_some_and(|p| p.name.starts_with("MATTE"))));
        let skin = kept.skin(renderer, model, satin);
        let mut vinyl_skins = HashSet::new();
        let mut uploaded = HashMap::new();
        for (&hash, t) in &model.textures {
            let skin = skin.as_ref().filter(|_| model.wears_vinyl(t));
            if skin.is_some() && satin {
                vinyl_skins.insert(hash);
            }
            let handle =
                skin.map(|skin| skin.handle).or_else(|| kept.texture(hash, t)).or_else(|| upload_texture(renderer, t));
            if let Some(handle) = handle {
                uploaded.insert(hash, (handle, blend_mode(Some(t))));
            }
        }
        let sides = model.textures.iter().map(|(&hash, t)| (hash, Sidedness::of(Some(t)))).collect();
        let paint = model.paint.as_ref().and_then(|p| p.light_material);
        // Fixed liveries supply their own pigment texture but still have coated body paint.
        let coated_livery =
            model.paint.as_ref().is_some_and(|p| p.name.starts_with("TRAFFIC_") || p.name.starts_with("COP_"));
        set_lighting(renderer, shading, to_sun);
        let window_tint = model.window_tint_material.filter(|_| shading != CarShading::Simple);
        if shading == CarShading::Simple {
            kept.release(renderer);
            return Self { uploaded, skin, sides, glossy: HashMap::new(), paint, window_tint, vinyl_skins };
        }
        let rig = match shading.is_original() {
            true => super::original_lighting::gameplay(to_sun, 1.0),
            false => lighting::rig(to_sun),
        };
        renderer.set_lighting_rig(&rig);
        let model_kind = match shading {
            CarShading::Original => GlossyModel::Shadowed,
            CarShading::OriginalUnshadowed => GlossyModel::VertexLit,
            _ => GlossyModel::Custom,
        };
        let is_bike = nfsmw_data::car::mods::bike::is_bike(&model.name);
        let used: HashSet<u32> = model
            .solids
            .values()
            .flat_map(|s| s.light_material_hashes.iter().copied())
            .chain(paint)
            .chain(window_tint)
            .collect();
        let mut glossy = HashMap::new();
        let mut make = |slot: Slot, material: GlossyMaterial| {
            glossy.insert(slot, (material, kept.glossy(renderer, slot, &material)));
        };
        for &hash in &used {
            let Some(material) = model.light_materials.get(&hash) else { continue };
            let mut material = match shading.is_original() {
                true => original_material(material, model_kind),
                false => glossy_material(material),
            };
            if matches!(shading, CarShading::Glossy | CarShading::GlossyLamps)
                && Some(hash) == paint
                && (model.paintable || coated_livery)
            {
                let finish = body.filter(|_| model.paintable);
                material.surface = finish.or_else(|| model.paint.as_ref().and_then(super::paint_surface::response));
                material.directional_flakes = lab;
                if finish.is_some() {
                    // Neutral base for arbitrary swatches, including over a tinted native pearl fallback.
                    material.diffuse_min = [1.0; 4];
                    material.diffuse_range = [0.0; 4];
                }
                material.wettable = material.surface.is_some();
            }
            if matches!(shading, CarShading::Glossy | CarShading::GlossyLamps) && Some(hash) != paint {
                material.surface = if background_actor && shading == CarShading::Glossy {
                    super::material_response::scene_response(&model.light_materials[&hash])
                } else {
                    super::material_response::response(&model.light_materials[&hash])
                };
            }
            if background_actor && shading == CarShading::Glossy && model.light_materials[&hash].name == "DULLPLASTIC" {
                // Cargo atlases already contain their colour; avoid the authored 1.2x diffuse boost.
                for (minimum, range) in material.diffuse_min[..3].iter_mut().zip(&mut material.diffuse_range[..3]) {
                    let facing = (*minimum + *range).clamp(0.0, 1.0);
                    *minimum = minimum.clamp(0.0, 1.0);
                    *range = facing - *minimum;
                }
            }
            // Lamp glass, and the panes of traffic, whose materials keep their own response otherwise.
            let name = &model.light_materials[&hash].name;
            let lens = matches!(name.as_str(), "HEADLIGHTGLASS" | "BRAKELIGHTGLASS");
            let pane = background_actor && name.starts_with("WINDSHIELD");
            material.clear_cover = !shading.is_original() && (lens || pane);
            material.background_actor = background_actor && shading == CarShading::Glossy;
            if is_bike {
                material.ambient_floor = BIKE_AMBIENT_FLOOR;
            }
            if Some(hash) == paint && !vinyl_skins.is_empty() {
                make(Slot::Vinyl, GlossyMaterial { coat_mask: true, overlay, ..material });
            }
            make(Slot::Authored(hash), material);
        }
        make(
            Slot::Fallback,
            GlossyMaterial {
                model: model_kind,
                background_actor: background_actor && shading == CarShading::Glossy,
                ambient_floor: if is_bike { BIKE_AMBIENT_FLOOR } else { 0.0 },
                ..Default::default()
            },
        );
        if shading == CarShading::GlossyLamps {
            let lit = Some(GlossySurface { kind: SurfaceKind::Emissive, roughness: 0.2, coat: 0.0 });
            let red = Some(GlossySurface { kind: SurfaceKind::EmissiveRed, roughness: 0.2, coat: 0.0 });
            for hash in used {
                let Some(authored) = model.light_materials.get(&hash) else { continue };
                let material = glossy_material(authored);
                make(Slot::Lamp(Some(hash)), GlossyMaterial { surface: lit, ..material });
                make(Slot::Brake(Some(hash)), GlossyMaterial { surface: red, ..material });
            }
            make(Slot::Lamp(None), GlossyMaterial { surface: lit, ..Default::default() });
            make(Slot::Brake(None), GlossyMaterial { surface: red, ..Default::default() });
            let panel = |kind| GlossyMaterial {
                surface: Some(GlossySurface { kind, roughness: 0.6, coat: 0.0 }),
                specular_min: [0.025; 3],
                envmap_min: 0.015,
                ..Default::default()
            };
            make(Slot::Running, panel(SurfaceKind::RunningRed));
            if uploaded.contains_key(&PLATE) {
                make(Slot::Plate, panel(SurfaceKind::LitPanel));
            }
        }
        kept.release(renderer);
        Self { uploaded, skin, sides, glossy, paint, window_tint, vinyl_skins }
    }

    fn glossy(&self, slot: Slot) -> Option<GlossyMaterialHandle> {
        self.glossy.get(&slot).map(|(_, handle)| *handle)
    }

    /// The light material drawn for `hash`: the paint's for the body groups, the tint's for the windshield.
    fn drawn(&self, hash: u32) -> u32 {
        match hash {
            CARSKIN => self.paint.unwrap_or(hash),
            WINDSHIELD => self.window_tint.unwrap_or(hash),
            _ => hash,
        }
    }

    /// The uploaded texture with this name hash, if the car draws it.
    pub fn texture(&self, hash: u32) -> Option<TextureHandle> {
        self.uploaded.get(&hash).map(|(handle, _)| *handle)
    }

    /// Free the textures and materials.
    pub fn destroy(self, renderer: &mut dyn RenderBackend) {
        let uploaded = self.uploaded.into_values().map(|(handle, _)| handle);
        // The paint surfaces share the skin.
        for handle in uploaded.chain(self.skin.map(|skin| skin.handle)).collect::<HashSet<_>>() {
            renderer.destroy_texture(handle);
        }
        for (_, handle) in self.glossy.into_values() {
            renderer.destroy_glossy_material(handle);
        }
    }

    pub fn enhanced_lamps(&self) -> bool {
        self.glossy.contains_key(&Slot::Lamp(None))
    }

    pub fn enhanced_lamps_for(&self, name: &str) -> bool {
        self.enhanced_lamps() && lamp_surface_allowed(name)
    }

    /// The lookup for one placement (left brakes show the mirrored caliper).
    pub fn for_placement<'a>(&'a self, swaps: &'a TextureSwaps, left_brake: bool) -> Lookup<'a> {
        Lookup { materials: self, swaps, left_brake, lamp_surface: true, window_decal: false, running: false }
    }

    /// Lamp glass sometimes reuses a lamp body texture slot; keep the cover non-emissive.
    pub fn for_solid<'a>(&'a self, swaps: &'a TextureSwaps, left_brake: bool, name: &str, slot: usize) -> Lookup<'a> {
        let mut lookup = self.for_placement(swaps, left_brake);
        lookup.lamp_surface = lamp_surface_allowed(name);
        use nfsmw_data::car::customization::DecalZone;
        lookup.window_decal = slot == DecalZone::FrontWindow.model_slot() || slot == DecalZone::RearWindow.model_slot();
        lookup
    }
}

#[cfg(test)]
mod tests;
/// Light the car's glossy surfaces by a sun in direction `to_sun` from the car. Simple shading keeps the
/// renderer's own single light, so nothing is set.
pub fn set_lighting(renderer: &mut dyn RenderBackend, shading: CarShading, to_sun: Vec3) {
    if shading == CarShading::Simple {
        return;
    }
    renderer.set_lighting_rig(&lighting::rig(to_sun));
}

pub struct Lookup<'a> {
    materials: &'a CarMaterials,
    swaps: &'a TextureSwaps,
    left_brake: bool,
    lamp_surface: bool,
    window_decal: bool,
    pub(crate) running: bool,
}

impl MaterialLookup for Lookup<'_> {
    fn texture_shading(&self, texture_hash: u32, light_material_hash: Option<u32>) -> Option<Shading> {
        if texture_hash == PLATE {
            return self.materials.glossy(Slot::Plate).map(Shading::Glossy);
        }
        if let Some(coated) = self.materials.glossy(Slot::Vinyl)
            && light_material_hash == Some(CARSKIN)
            && self.materials.vinyl_skins.contains(&self.swaps.resolve_for(texture_hash, self.left_brake))
        {
            return Some(Shading::Glossy(coated));
        }
        if !self.lamp_surface || !self.swaps.lamp_is_on(texture_hash) {
            return None;
        }
        let slot = match TextureSwaps::is_brake_lamp(texture_hash) {
            true if self.running => return self.materials.glossy(Slot::Running).map(Shading::Glossy),
            true => Slot::Brake,
            false => Slot::Lamp,
        };
        let fallback = self.materials.glossy(slot(None))?;
        let Some(light_material_hash) = light_material_hash else {
            return Some(Shading::Glossy(fallback));
        };
        let hash = self.materials.drawn(light_material_hash);
        Some(Shading::Glossy(self.materials.glossy(slot(Some(hash))).unwrap_or(fallback)))
    }
    fn material(&self, texture_hash: u32) -> Option<(TextureHandle, BlendMode)> {
        // A replacement the packs don't have falls back to the placeholder itself.
        let swapped = self.swaps.resolve_for(texture_hash, self.left_brake);
        let uploaded = &self.materials.uploaded;
        let &(texture, blend) = uploaded.get(&swapped).or_else(|| uploaded.get(&texture_hash))?;
        let blend = match (self.window_decal, blend) {
            (true, BlendMode::AlphaBlend) => BlendMode::AlphaOverlay,
            _ => blend,
        };
        Some((texture, blend))
    }

    fn draws(&self, texture_hash: u32) -> bool {
        !self.swaps.hidden.contains(&texture_hash)
    }

    /// The faces of the texture drawn in its place, as `material` resolves it.
    fn two_sided(&self, texture_hash: u32, effect_id: u32) -> bool {
        let swapped = self.swaps.resolve_for(texture_hash, self.left_brake);
        let sides = &self.materials.sides;
        let side = sides.get(&swapped).or_else(|| sides.get(&texture_hash));
        side.is_none_or(|s| s.draws_both(crate::scenes::culling::culls_blended(effect_id)))
    }

    /// Body groups name `CARSKIN`, which stands for the paint's light material.
    fn shading(&self, light_material_hash: u32) -> Option<Shading> {
        let fallback = self.materials.glossy(Slot::Fallback)?;
        let hash = self.materials.drawn(light_material_hash);
        Some(Shading::Glossy(self.materials.glossy(Slot::Authored(hash)).unwrap_or(fallback)))
    }
}
