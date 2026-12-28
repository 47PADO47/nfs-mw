//! What another dress of the car on show takes over from the one it wears, so a step in a garage uploads only what it changes.

use std::collections::HashMap;
use std::sync::Arc;

use blackbox_gfx::{
    BlendMode, GlossyMaterial, GlossyMaterialHandle, PixelFormat, RenderBackend, TextureDesc, TextureHandle,
};
use blackbox_tpk::Texture;
use nfsmw_data::car::CarModel;

use super::{CarMaterials, Slot};

/// The painted vinyl in the renderer, with what it was painted from.
pub(super) struct Skin {
    pub(super) handle: TextureHandle,
    size: [u32; 2],
    layer: Arc<Texture>,
    rgb: [u8; 3],
    coverage: bool,
}

/// The materials of the car on show and the model they were made for, while another dress of that car takes over what it
/// still uses of them. What is left is freed when the new materials are complete.
#[derive(Default)]
pub(super) struct Kept<'a> {
    model: Option<&'a CarModel>,
    uploaded: HashMap<u32, (TextureHandle, BlendMode)>,
    skin: Option<Skin>,
    glossy: HashMap<Slot, (GlossyMaterial, GlossyMaterialHandle)>,
}

impl<'a> Kept<'a> {
    pub(super) fn new(mut materials: CarMaterials, model: &'a CarModel) -> Self {
        let skin = materials.skin.take();
        if let Some(skin) = &skin {
            materials.uploaded.retain(|_, (handle, _)| *handle != skin.handle);
        }
        Self { model: Some(model), uploaded: materials.uploaded, skin, glossy: materials.glossy }
    }

    /// The upload of `texture`, if the car on show has the same one.
    pub(super) fn texture(&mut self, hash: u32, texture: &Texture) -> Option<TextureHandle> {
        let shown = self.model?.textures.get(&hash)?;
        if !self.uploaded.contains_key(&hash) || shown != texture {
            return None;
        }
        self.uploaded.remove(&hash).map(|(handle, _)| handle)
    }

    /// The material of `slot` made from `material`: the one on show if it is equal, else a new one.
    pub(super) fn glossy(
        &mut self,
        renderer: &mut dyn RenderBackend,
        slot: Slot,
        material: &GlossyMaterial,
    ) -> GlossyMaterialHandle {
        if self.glossy.get(&slot).is_some_and(|(shown, _)| shown == material) {
            return self.glossy.remove(&slot).expect("found material").1;
        }
        renderer.create_glossy_material(material)
    }

    /// The vinyl of `model` over its paint: the picture on show if nothing of it changed, that texture painted again if it
    /// has the same size, else a new one.
    pub(super) fn skin(&mut self, renderer: &mut dyn RenderBackend, model: &CarModel, coverage: bool) -> Option<Skin> {
        let layer = model.vinyl.as_ref()?;
        let rgb = model.paint.as_ref()?.rgb;
        let same = |skin: &Skin| Arc::ptr_eq(&skin.layer, layer) && (skin.rgb, skin.coverage) == (rgb, coverage);
        if self.skin.as_ref().is_some_and(same) {
            return self.skin.take();
        }
        let painted = model.vinyl_skin(coverage)?;
        let size = [painted.width, painted.height];
        let _trace = blackbox_trace::scope("Car upload: vinyl skin");
        let painted_on = |handle| Skin { handle, size, layer: Arc::clone(layer), rgb, coverage };
        let repainted =
            |shown: &mut Skin| shown.size == size && renderer.replace_texture(shown.handle, size, &painted.rgba);
        if let Some(shown) = self.skin.take_if(repainted) {
            return Some(painted_on(shown.handle));
        }
        Some(painted_on(renderer.create_texture(&TextureDesc {
            label: &layer.name,
            width: painted.width,
            height: painted.height,
            format: PixelFormat::Rgba8,
            mips: vec![&painted.rgba],
        })))
    }

    pub(super) fn release(self, renderer: &mut dyn RenderBackend) {
        for handle in self.uploaded.into_values().map(|(handle, _)| handle).chain(self.skin.map(|skin| skin.handle)) {
            renderer.destroy_texture(handle);
        }
        for (_, handle) in self.glossy.into_values() {
            renderer.destroy_glossy_material(handle);
        }
    }
}
