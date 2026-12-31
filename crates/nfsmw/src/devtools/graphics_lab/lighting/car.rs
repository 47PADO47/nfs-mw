//! Player-facing car lighting with independent diagnostic overrides.
use super::super::kit::{self, Fmt};
use super::super::{GraphicsLab, Settings};
use crate::settings::CarShading;
use blackbox_gfx::RenderExperiments;

/// What the car lighting row says.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lighting {
    Original,
    Enhanced,
    /// Enhanced with some of its parts off.
    Tuned,
}

impl Lighting {
    fn name(self) -> &'static str {
        match self {
            Self::Original => "Original PC",
            Self::Enhanced => "Enhanced",
            Self::Tuned => "Tuned",
        }
    }
}

fn enhanced(options: &RenderExperiments) -> bool {
    options.paint_response
        && options.clearcoat
        && options.car_skylight
        && options.weather_car_lighting
        && options.local_reflection_correction
}

fn select(settings: &mut Settings, options: &mut RenderExperiments, original: bool) {
    if original {
        settings.car_shading = CarShading::Original;
        return;
    }
    settings.car_shading = CarShading::Glossy;
    options.paint_response = true;
    options.clearcoat = true;
    options.car_skylight = true;
    options.weather_car_lighting = true;
    options.local_reflection_correction = true;
}

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let d = super::super::profiles::defaults(settings).appearance.lighting;
    let projected = lab.options.shadow_projection.is_some();
    let material = lab.options.original_world_materials;
    let custom = super::dependencies::for_selection(settings.car_shading, material, projected).custom_car;
    kit::heading(ui, "Cars");
    let mut look = match (settings.car_shading, enhanced(&lab.options)) {
        (CarShading::Glossy, true) => Lighting::Enhanced,
        (CarShading::Glossy, false) => Lighting::Tuned,
        _ => Lighting::Original,
    };
    let all: &[Lighting] = match look {
        Lighting::Tuned => &[Lighting::Original, Lighting::Enhanced, Lighting::Tuned],
        _ => &[Lighting::Original, Lighting::Enhanced],
    };
    let help = "Enhanced lights each paint, glass and metal by its own finish and by what is around the car. Original PC rebuilds the old look.";
    if kit::pick_named(ui, "Car lighting", &mut look, all, None, |look| look.name().to_owned(), help) {
        select(settings, &mut lab.options, look == Lighting::Original);
    }
    if custom {
        let o = &mut lab.options;
        let help = "Every car mirrors its own surroundings, not only yours.";
        kit::toggle(ui, "Per-car environment lighting", &mut o.per_car_environment, d.per_car_environment, help);
        kit::needs(ui, o.car_skylight, "Turn on Ambient light on cars in Car lighting details.", |ui| {
            let help = "Fill light in the shade. Sunlight and reflections stay as they are.";
            let value = &mut o.indirect_strength;
            kit::slider(ui, "Ambient strength", value, 0.0..=2.0, d.indirect_strength, Fmt::TIMES, help);
        });
    }
    kit::group(ui, "Car lighting details", |ui| {
        kit::needs(ui, custom, "For Enhanced car lighting.", |ui| parts(ui, &mut lab.options, &d));
    });
}

/// The parts Enhanced switches on together, each on its own.
fn parts(ui: &mut egui::Ui, o: &mut RenderExperiments, d: &RenderExperiments) {
    let help = "Highlights and reflections by paint, metal, glass and carbon.";
    kit::toggle(ui, "Material response", &mut o.paint_response, d.paint_response, help);
    kit::needs(ui, o.paint_response, "Turn on Material response.", |ui| {
        let help = "Clear coat, metal flakes, pearl, matte and chrome with physical reflections. Off is the earlier enhanced paint.";
        kit::toggle(ui, "Layered car paint", &mut o.layered_paint, d.layered_paint, help);
    });
    let help = "A gloss coat over the paint. Matte paint gets a weak one, glass none.";
    kit::toggle(ui, "Clearcoat", &mut o.clearcoat, d.clearcoat, help);
    let help = "Puts nearby things at the right place in the reflection.";
    kit::toggle(
        ui,
        "Parallax-corrected reflections",
        &mut o.local_reflection_correction,
        d.local_reflection_correction,
        help,
    );
    let help = "Sunlight on cars dims with the clouds, as on the world.";
    kit::toggle(ui, "Weather-matched sunlight", &mut o.weather_car_lighting, d.weather_car_lighting, help);
    let help = "Soft light from the sky, the road and roofs in place of fixed fill lights.";
    kit::toggle(ui, "Ambient light on cars", &mut o.car_skylight, d.car_skylight, help);
    kit::needs(ui, o.car_skylight, "Turn on Ambient light on cars.", |ui| {
        kit::slider(ui, "Sky ambient strength", &mut o.sky_strength, 0.0..=2.0, d.sky_strength, Fmt::TIMES, "");
        kit::slider(
            ui,
            "Ground ambient strength",
            &mut o.ground_strength,
            0.0..=2.0,
            d.ground_strength,
            Fmt::TIMES,
            "",
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn switching_material_modes_keeps_tuning_and_unrelated_quality() {
        let mut settings = Settings::from(crate::settings::Partial::default());
        let mut options = RenderExperiments {
            sky_strength: 0.85,
            ground_strength: 0.45,
            indirect_strength: 1.2,
            cached_reflections: false,
            ..Default::default()
        };
        select(&mut settings, &mut options, false);
        assert!(enhanced(&options));
        assert_eq!(settings.car_shading, CarShading::Glossy);
        select(&mut settings, &mut options, true);
        assert_eq!(settings.car_shading, CarShading::Original);
        assert_eq!((options.sky_strength, options.ground_strength, options.indirect_strength), (0.85, 0.45, 1.2));
        assert!(!options.cached_reflections);
        options.clearcoat = false;
        assert!(!enhanced(&options));
    }
}
