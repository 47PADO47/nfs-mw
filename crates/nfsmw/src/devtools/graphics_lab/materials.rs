//! Textures and surfaces of the world, except the roads.
use super::kit::{self, Fmt};
use super::*;
use crate::modding::content::surfaces;
use crate::settings::{CarShading, TextureFiltering};

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let all = profiles::defaults(settings);
    let d = all.appearance.lighting;
    kit::heading(ui, "Textures");
    let restart = lab.caps.is_some_and(|c| c.restart_required.contains(blackbox_gfx::Setting::TextureFiltering));
    let help = match restart {
        true => "Sharpness of textures seen at an angle. Applies after a restart.",
        false => "Sharpness of textures seen at an angle.",
    };
    let name = |filtering: &TextureFiltering| filtering.label().to_owned();
    let value = &mut settings.texture_filtering;
    kit::pick_named(ui, "Texture filtering", value, &TextureFiltering::ALL, all.texture_filtering, name, help);
    let worn = lab.missing_page(settings, PageSetting::Wear);
    let o = &mut lab.options;
    let help = match surfaces::any_maps() {
        true => "Repeating walls and ground differ from place to place, with some wear. Nothing in the picture moves.",
        false => "Some wear on walls and ground, and less repeating grass and earth. A mod can also vary the bricks.",
    };
    kit::toggle(ui, "Surface variation", &mut o.surface_variation, d.surface_variation, help);
    if o.surface_variation {
        let help = "How strong the stains, streaks and patches are.";
        rule(ui, worn, |ui| {
            kit::slider(ui, "Surface wear", &mut o.surface_wear, 0.0..=2.0, d.surface_wear, Fmt::TIMES, help);
        });
    }
    kit::needs(ui, !o.surface_variation, "Turn off Surface variation to use this older way.", |ui| {
        let help = "The older way: slides the picture along the wall.";
        kit::toggle(ui, "Texture variation", &mut o.texture_variation, d.texture_variation, help);
    });
    let help = "Graffiti, posters and dirt on walls and ground, from mods that have them.";
    kit::needs(ui, surfaces::any_decals(), "No mod that is on has decals.", |ui| {
        kit::toggle(ui, "Decals", &mut o.surface_decals, d.surface_decals, help);
    });
    let help = "Depth in surfaces whose texture mod has a height map, such as cobbles.";
    kit::toggle(ui, "Parallax occlusion mapping", &mut o.parallax, d.parallax, help);
    if o.parallax {
        kit::slider(ui, "Parallax depth", &mut o.parallax_depth, 0.0..=15.0, d.parallax_depth, Fmt::unit(" cm"), "");
        kit::slider(ui, "Parallax samples", &mut o.parallax_steps, 4..=64, d.parallax_steps, Fmt::NUMBER, "");
        let value = &mut o.parallax_distance;
        kit::slider(ui, "Parallax distance", value, 5.0..=200.0, d.parallax_distance, Fmt::METRES, "");
    }
    kit::heading(ui, "Surfaces");
    let help = "Depth behind shop windows, soft reflections and some lit rooms at dusk.";
    kit::toggle(ui, "Enhanced windows", &mut o.enhanced_windows, d.enhanced_windows, help);
    kit::needs(ui, o.shadow_projection.is_none(), "Needs the cascade shadow system.", |ui| {
        let help = "Sun and lamps shine on scenery by how rough it is.";
        kit::toggle(ui, "World specular", &mut o.world_specular, d.world_specular, help);
        kit::needs(ui, o.world_specular, "Turn on World specular.", |ui| {
            let help = "Softens highlights that would flicker.";
            kit::toggle(ui, "Specular anti-aliasing", &mut o.world_specular_aa, d.world_specular_aa, help);
        });
    });
    let name = |shading: &CarShading| shading.label().to_owned();
    let help = "How car surfaces are drawn. Car lighting, on the Lighting page, picks this for you.";
    kit::pick_named(ui, "Car shading", &mut settings.car_shading, &CarShading::ALL, all.car_shading, name, help);
}
