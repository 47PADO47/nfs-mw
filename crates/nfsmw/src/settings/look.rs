//! The look of a new profile (docs/graphics-menu.md): `standard_look.toml` and `new_profile.toml` in `nfsmw-config`, a layer under
//! what the player set and over the built-in defaults. A profile from before them keeps what it had, so an update never
//! changes a look the player is used to. A file says which it is by a mark, written with its first settings.

use std::path::Path;
use std::sync::OnceLock;

use nfsmw_config::settings::look::{first, has_look, mark, of, table};
use toml::Table;

use super::{Partial, Settings, UpscaleMode, file};

fn read(look: &Table) -> Partial {
    file::parse(&look.to_string(), "the standard look")
}

/// The look of a profile that starts now, as a layer.
pub fn layer() -> Partial {
    static LAYER: OnceLock<Partial> = OnceLock::new();
    *LAYER.get_or_init(|| read(table()))
}

/// The look profiles started with before.
fn first_layer() -> Partial {
    static LAYER: OnceLock<Partial> = OnceLock::new();
    *LAYER.get_or_init(|| read(first()))
}

/// The built-in defaults with the look over them: what "back to the default" means.
pub fn standard() -> Settings {
    static SETTINGS: OnceLock<Settings> = OnceLock::new();
    *SETTINGS.get_or_init(|| layer().into())
}

/// The same for the look profiles started with before.
pub fn first_standard() -> Settings {
    static SETTINGS: OnceLock<Settings> = OnceLock::new();
    *SETTINGS.get_or_init(|| first_layer().into())
}

/// The look that goes with this settings file.
pub(super) fn of_file(file: &Table) -> Partial {
    match of(file) {
        Some(look) if look == table() => layer(),
        Some(_) => first_layer(),
        None => Partial::default(),
    }
}

/// The text of a settings file that is about to be written, marked as one with the standard look when it is new.
pub(super) fn marked(text: String) -> String {
    match text.parse::<Table>() {
        Ok(mut table) if has_look(&table) => {
            mark(&mut table);
            table.to_string()
        }
        _ => text,
    }
}

/// The layer under the settings file at `path`: its look, or nothing for a profile from before that.
pub(super) fn under(path: Option<&Path>) -> Partial {
    let text = path.and_then(|path| std::fs::read_to_string(path).ok()).unwrap_or_default();
    text.parse().map(|file| of_file(&file)).unwrap_or_default()
}

/// The settings the file at `path` gives by itself.
pub fn saved(path: &Path) -> Settings {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    resolve(file::parse(&text, "the settings file"), under(Some(path)))
}

/// `set`, with the look under it. A named preset on the command line or in the file goes between them.
pub(super) fn resolve(set: Partial, look: Partial) -> Settings {
    let mut preset = set.graphics_preset.unwrap_or_default().layer();
    if look.upscaler == Some(UpscaleMode::Auto) && preset.is_full_size() {
        preset.upscaler = None;
    }
    set.or(preset).or(look).into()
}

impl Settings {
    /// Take the picture of `from`: materials, light, detail, reflections, shadows, post effects. Not the window, the
    /// frame rate, the upscaler, or effects such as smoke and sparks.
    pub fn copy_appearance(&mut self, from: &Settings) {
        self.detail = from.detail;
        self.appearance = from.appearance;
        self.graphics_preset = from.graphics_preset;
        self.car_shading = from.car_shading;
        self.shadows = from.shadows;
        self.reflections = from.reflections;
        self.reflection_extra.distance = from.reflection_extra.distance;
        self.reflection_extra.lod = from.reflection_extra.lod;
        self.reflection_extra.content = from.reflection_extra.content;
        self.reflection_cube_size = from.reflection_cube_size;
        self.texture_filtering = from.texture_filtering;
        self.rain_droplet_scale = from.rain_droplet_scale;
        self.road_reflections = from.road_reflections;
        self.road_reflection_resolution = from.road_reflection_resolution;
        self.ao = from.ao;
        self.ao_intensity = from.ao_intensity;
        self.ao_compare = from.ao_compare;
        self.ao_depth_mips = from.ao_depth_mips;
        self.ao_method = from.ao_method;
        self.post_tonemap = from.post_tonemap;
        self.post_aa = from.post_aa;
        self.visual_treatment = from.visual_treatment;
    }

    /// [`copy_appearance`](Self::copy_appearance), except what belongs to the PC and not to the look.
    pub fn wear(&mut self, from: &Settings) {
        let own = self.appearance;
        self.copy_appearance(from);
        self.appearance.display = own.display;
        self.appearance.dlss_model = own.dlss_model;
        self.appearance.ray_reconstruction = own.ray_reconstruction;
        self.appearance.lighting.freeze_sun = own.lighting.freeze_sun;
        self.appearance.lighting.lighting_debug = own.lighting.lighting_debug;
    }
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
