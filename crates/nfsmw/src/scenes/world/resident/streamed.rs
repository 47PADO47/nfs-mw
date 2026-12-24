//! The streamed textures of a section's resources (`texture_stream.rs`).

use std::sync::Arc;

use blackbox_gfx::RenderBackend;
use blackbox_tpk::Texture;
use nfsmw_data::world::{FinerLevels, Picture, SectionData};

use super::SectionResources;
use super::prepare::{ModelSpans, PreparedInstance};
use crate::scenes::world::texture_stream::{Use, uses};

/// The textures that came without the levels in `finer`, with them. One whose levels cannot be read is left out, with a warning.
fn made_whole(textures: &[Texture], finer: &[&FinerLevels]) -> Vec<Texture> {
    let whole = |finer: &&FinerLevels| {
        let texture = textures.iter().find(|texture| texture.name_hash == finer.name_hash)?;
        match (Picture { texture: Arc::new(texture.clone()), finer: Some(FinerLevels::clone(finer)) }).whole() {
            Ok(whole) => Some(Arc::unwrap_or_clone(whole)),
            Err(error) => {
                log::warn!("the texture {} stays coarse: {error}", texture.name);
                None
            }
        }
    };
    finer.iter().filter_map(whole).collect()
}

impl SectionResources {
    /// Upload the textures of `data` whose hash is not resident yet.
    pub fn upload_textures(&mut self, renderer: &mut dyn RenderBackend, data: &SectionData) {
        self.upload_streamed(renderer, &data.textures, &data.decoded, &data.finer);
    }

    /// Upload the textures whose hash is not resident yet, and stream those that came without the levels in `finer`.
    pub fn upload_streamed(
        &mut self,
        renderer: &mut dyn RenderBackend,
        textures: &[Texture],
        decoded: &[Option<Vec<u8>>],
        finer: &[FinerLevels],
    ) {
        // A replacement took the place of a texture when it does not have the size the rest of the levels belong to.
        let cut = |finer: &&FinerLevels| {
            let first = textures.iter().find(|texture| texture.name_hash == finer.name_hash);
            first.is_some_and(|texture| texture.width == finer.width >> finer.levels && texture.format == finer.format)
        };
        let mut finer: Vec<&FinerLevels> = finer.iter().filter(cut).collect();
        finer.retain(|finer| !self.materials.contains_key(&finer.name_hash));
        if !renderer.resizes_textures() {
            // The whole ones first: a texture that is there already is not uploaded again.
            self.upload_coarse_list(renderer, &made_whole(textures, &finer), &[], |_| 0);
            finer.clear();
        }
        let missing: std::collections::HashMap<u32, u32> = finer.iter().map(|f| (f.name_hash, f.levels)).collect();
        self.upload_coarse_list(renderer, textures, decoded, |hash| missing.get(&hash).copied().unwrap_or(0));
        for finer in finer {
            let Some(&(handle, _)) = self.materials.get(&finer.name_hash) else { continue };
            if let Some(finer) = finer.clone().without_finest(self.texture_discard) {
                self.stream.add(handle, finer);
            }
        }
    }

    /// Keep the frames of the animations here whole: they are drawn in place of another texture, whose distance is the one known.
    pub(in crate::scenes::world) fn pin_frames(&mut self) {
        for frame in self.anims.iter().flat_map(|anim| &anim.frames) {
            self.stream.pin(*frame);
        }
    }

    /// Remember how far the textures stretch over the shared models `models`.
    pub(in crate::scenes::world) fn learn_spans(&mut self, models: Vec<ModelSpans>) {
        for (model, spans) in models {
            if self.stream.wears(&spans) {
                self.spans.insert(model, spans);
            } else {
                self.spans.remove(&model);
            }
        }
    }

    /// Where `placed` wear the streamed textures of these, the shared sets' resources; `own` are the models of the section they are in.
    pub(in crate::scenes::world) fn uses_of(&self, placed: &[PreparedInstance], own: Vec<ModelSpans>) -> Vec<Use> {
        let own: std::collections::HashMap<_, _> =
            own.into_iter().filter(|(_, spans)| self.stream.wears(spans)).collect();
        let spans = |model: u32| own.get(&model).or_else(|| self.spans.get(&model)).map(|spans| &**spans);
        uses(&self.stream, placed.iter().map(PreparedInstance::worn), spans)
    }
}
