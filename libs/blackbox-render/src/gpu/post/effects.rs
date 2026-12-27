//! Building the post-effect passes from [`PostSettings`] and the renderer's switch for them.

use super::bloom::BloomPass;
use super::fxaa::FxaaPass;
use super::tonemap::TonemapPass;
use super::{PostChain, PostPass};
use crate::gpu::Renderer;
use crate::{PostEffect, PostSettings};

/// The passes for `settings` in execution order.
fn build(
    device: &wgpu::Device,
    settings: &PostSettings,
    profile: Option<&super::treatment::Profile>,
    hdr: bool,
    cache: Option<&wgpu::PipelineCache>,
    carry: Option<super::auto_exposure::Carry>,
) -> Vec<Box<dyn PostPass>> {
    let mut passes: Vec<Box<dyn PostPass>> = Vec::new();
    if let Some(tuning) = settings.auto_exposure
        && device.limits().max_compute_workgroup_storage_size >= 256
    {
        passes.push(Box::new(super::auto_exposure::Exposure::new(device, tuning, cache, carry)));
    }
    for effect in settings.effects() {
        if hdr && effect == PostEffect::Tonemap {
            continue;
        }
        match effect {
            PostEffect::SceneTreatment => {
                if settings.colour_treatment <= 0.0 || profile.is_none() {
                    continue;
                }
                passes.push(Box::new(super::treatment::TreatmentPass::new(
                    device,
                    settings,
                    profile.expect("profile checked above"),
                    cache,
                )))
            }
            PostEffect::Bloom => passes.push(Box::new(BloomPass::new(device, settings, cache))),
            PostEffect::Fxaa => passes.push(Box::new(FxaaPass::new(device, cache))),
            PostEffect::Tonemap => passes.push(Box::new(TonemapPass::new(device, settings, cache))),
            PostEffect::Vignette => {
                passes.push(Box::new(super::vignette::VignettePass::new(device, settings.vignette, cache)))
            }
        }
    }
    passes
}

impl PostChain {
    /// Rebuild the effect passes at the front of the chain from the current settings and profile, then give
    /// every pass the display mapping. Used when the effect list is invalid: a profile or a display change.
    pub(super) fn rebuild_effects(&mut self, device: &wgpu::Device) {
        // The adapted exposure survives the rebuild: changing any post setting must not reset or re-adapt it.
        self.dormant_bloom = None;
        let carry = self.passes[..self.effect_count].iter_mut().find_map(|pass| pass.take_exposure());
        let fresh =
            build(device, &self.settings, self.profile.as_ref(), self.display.is_some(), self.cache.as_ref(), carry);
        let count = fresh.len();
        self.passes.splice(..self.effect_count, fresh);
        self.effect_count = count;
        self.set_picture(device, self.settings.picture);
        for pass in &mut self.passes[..count] {
            pass.set_look(&self.look);
        }
        for pass in &mut self.passes {
            pass.set_display(self.display);
        }
    }

    /// Profile changes invalidate the effect list even when the user settings stay the same.
    pub(super) fn set_treatment(&mut self, device: &wgpu::Device, profile: Option<super::treatment::Profile>) {
        self.profile = profile;
        self.look = blackbox_gfx::ColourLook::default();
        self.rebuild_effects(device);
    }

    /// Blend the scene profile towards a look and set its brightness, keeping its gain map and passes. Returns whether
    /// anything changed; without a profile nothing does.
    pub(in crate::gpu) fn set_look(&mut self, look: blackbox_gfx::ColourLook) -> bool {
        let look = look.sanitized();
        if self.profile.is_none() || look == self.look {
            return false;
        }
        self.look = look;
        for pass in &mut self.passes[..self.effect_count] {
            pass.set_look(&look);
        }
        true
    }

    /// Replace the effect passes at the front of the chain with those `settings` ask for. Returns
    /// whether anything changed. Other passes stay.
    pub(in crate::gpu) fn set_effects(&mut self, device: &wgpu::Device, settings: PostSettings) -> bool {
        let settings = settings.sanitized();
        if settings == self.settings {
            return false;
        }
        self.set_film(device, settings.film);
        self.set_picture(device, settings.picture);
        self.settings.film = settings.film;
        self.settings.picture = settings.picture;
        // The scene draws sun glare before the post chain and reads its strength each frame. Pausing changes
        // that strength, but no effect pass. Still report the change so the renderer checks its HDR targets.
        self.settings.sun_glare = settings.sun_glare;
        if self.settings == settings {
            return true;
        }
        let bloom_edit = PostSettings { physical_bloom: settings.physical_bloom, ..self.settings } == settings;
        self.settings = settings;
        if bloom_edit {
            self.update_bloom(device);
            return true;
        }
        self.rebuild_effects(device);
        true
    }

    fn update_bloom(&mut self, device: &wgpu::Device) {
        let effects = &self.passes[..self.effect_count];
        if let Some(i) = effects.iter().position(|p| p.name() == "bloom") {
            self.dormant_bloom = Some(self.passes.remove(i));
            self.effect_count -= 1;
        }
        let physical = self.settings.physical_bloom > 0.0;
        if !physical && self.settings.bloom_intensity == 0.0 {
            return;
        }
        // Physical bloom sees scene light before colour treatment. Legacy bloom sees the graded scene.
        let index = self.passes[..self.effect_count]
            .iter()
            .take_while(|pass| pass.name() == "auto-exposure" || (!physical && pass.name() == "scene treatment"))
            .count();
        let mut pass = self
            .dormant_bloom
            .take()
            .unwrap_or_else(|| Box::new(BloomPass::new(device, &self.settings, self.cache.as_ref())));
        pass.set_bloom(&self.settings);
        self.passes.insert(index, pass);
        self.effect_count += 1;
    }

    pub(in crate::gpu) fn effect_settings(&self) -> PostSettings {
        self.settings
    }
}

impl Renderer {
    pub(crate) fn set_scene_treatment(
        &mut self,
        profile: Option<&blackbox_gfx::ColourTreatment>,
        gain: Option<&blackbox_gfx::RgbaImage>,
    ) {
        let profile = profile.filter(|p| p.is_valid()).map(|p| super::treatment::Profile {
            settings: *p,
            gain: super::treatment::gain_texture(&self.device, &self.queue, gain),
            luma_format: self.hdr_format,
        });
        self.post.set_treatment(&self.device, profile);
        self.refresh_targets();
    }

    /// Turn the post-process effects (bloom, tone mapping, FXAA) on or off and set their strength.
    /// They run on the scene at the internal render size, before the output; the UI is never
    /// affected. The default [`PostSettings`] runs none, so the frame is the plain clamped scene.
    /// Values are clamped into their ranges; setting the current value again does nothing.
    pub fn set_post_effects(&mut self, settings: PostSettings) {
        if self.post.set_effects(&self.device, settings) {
            self.refresh_targets();
        }
    }

    /// The post-process settings in effect (after clamping).
    pub fn post_effects(&self) -> PostSettings {
        self.post.effect_settings()
    }
}
