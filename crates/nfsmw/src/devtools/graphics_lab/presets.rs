//! Quick session presets and reversible comparison snapshots.
use super::kit;
use super::quality::Quality;
use super::*;

impl GraphicsLab {
    pub(super) fn remember_startup(&mut self, settings: &Settings) {
        self.original.get_or_insert((settings.appearance.lighting, *settings));
    }
    pub(super) fn restore_startup(&mut self, settings: &mut Settings) {
        let Some((options, snapshot)) = self.original else { return };
        self.options = options;
        restore_graphics(settings, &snapshot);
    }
    fn select_quality(&mut self, quality: Quality, settings: &mut Settings) {
        let requested = settings.renderer;
        if let Some(caps) = self.caps {
            settings.renderer = match caps.renderer {
                "blackbox" => crate::settings::RendererKind::Blackbox,
                _ => crate::settings::RendererKind::Bevy,
            };
        }
        self.options = RenderExperiments { freeze_sun: self.options.freeze_sun, ..quality.apply(settings) };
        settings.renderer = requested;
    }
    fn experiment_preset(&mut self, preset: &str) {
        self.options = RenderExperiments {
            freeze_sun: self.options.freeze_sun,
            lighting_debug: self.options.lighting_debug,
            original_world_materials: self.options.original_world_materials,
            ..preset_options(preset)
        };
    }
}

pub(super) fn hotkeys(
    mut lab: ResMut<GraphicsLab>,
    keys: Res<ButtonInput<KeyCode>>,
    mut settings: ResMut<Settings>,
    gui: Option<Res<crate::gui::Gui>>,
) {
    if !lab.open {
        return;
    }
    if (keys.pressed(KeyCode::ControlLeft) || keys.pressed(KeyCode::ControlRight)) && keys.just_pressed(KeyCode::KeyS) {
        lab.save_requested = true;
    }
    if gui.is_some_and(|gui| gui.ctx.egui_wants_keyboard_input()) {
        return;
    }
    lab.remember_startup(&settings);
    for (key, preset) in [
        (KeyCode::Digit1, Quality::Low),
        (KeyCode::Digit2, Quality::Balanced),
        (KeyCode::Digit3, Quality::High),
        (KeyCode::Digit4, Quality::VeryHigh),
    ] {
        if preset == Quality::VeryHigh && !super::view::blackbox(&lab, &settings) {
            continue;
        }
        if keys.just_pressed(key) {
            lab.select_quality(preset, &mut settings);
        }
    }
    if keys.just_pressed(KeyCode::Digit0) {
        lab.restore_startup(&mut settings);
    }
}

/// The overview: the choices that set many others at once.
pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let native = super::view::blackbox(lab, settings);
    kit::heading(ui, "Everything at once");
    if native {
        style(ui, lab, settings);
    }
    let mut levels = vec![Quality::Low, Quality::Balanced, Quality::High];
    if native {
        levels.push(Quality::VeryHigh);
    }
    let current = levels.iter().position(|level| {
        let mut expected = *settings;
        expected.select_overall_quality(*level);
        expected == *settings
    });
    let mut chosen = current.map(|at| levels[at]);
    let options: Vec<Option<Quality>> = levels.into_iter().map(Some).collect();
    let name = |level: &Option<Quality>| match level {
        Some(level) => quality_name(*level).to_owned(),
        None => "Own mix".to_owned(),
    };
    let help = "How much shadows, ambient shade and reflections may cost. Keys 1 to 4. The style, resolution and upscaling stay.";
    if kit::pick_named(ui, "Quality", &mut chosen, &options, None::<Option<Quality>>, name, help)
        && let Some(level) = chosen
    {
        lab.select_quality(level, settings);
    }
    saved::show(ui, lab, settings);
    kit::heading(ui, "This session");
    if kit::action(ui, "As it was at the start", "Restore", "The graphics this session began with. Key 0.") {
        lab.restore_startup(settings);
    }
    if native {
        kit::group(ui, "Lighting tests", |ui| {
            let names = ["Off", "Sky", "Sun", "Far", "Detail", "Coat"];
            let help = "Adds one layer of light at a time, to see what each does. Not for playing.";
            if let Some(at) = kit::buttons(ui, "Layers", &names, help) {
                lab.experiment_preset(["baseline", "ambient", "shadows", "distance", "detail", "modern"][at]);
            }
        });
    }
}

fn style(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    use crate::settings::VisualStyle;
    let mut style = settings.visual_style();
    let name = |style: &VisualStyle| style.label().to_owned();
    let help = "The look of materials and light. The quality stays.";
    if kit::pick_named(ui, "Style", &mut style, &[VisualStyle::OriginalPc, VisualStyle::Enhanced], None, name, help) {
        settings.select_visual_style(style);
        lab.options = settings.appearance.lighting;
    }
}

fn quality_name(quality: Quality) -> &'static str {
    match quality {
        Quality::Low => "Low",
        Quality::Balanced => "Balanced",
        Quality::High => "High",
        Quality::VeryHigh => "Very high",
    }
}

/// Remember the graphics as A.
pub(super) fn store(lab: &mut GraphicsLab, settings: &Settings) {
    lab.saved = Some((lab.options, *settings));
    lab.message = Some("Stored as A. Change something, then swap to compare.".into());
}

/// Trade the graphics for the stored ones.
pub(super) fn swap(lab: &mut GraphicsLab, settings: &mut Settings) {
    let Some((options, snapshot)) = lab.saved else { return };
    lab.saved = Some((lab.options, *settings));
    lab.options = options;
    restore_graphics(settings, &snapshot);
}

pub(super) fn restore_graphics(settings: &mut Settings, snapshot: &Settings) {
    restore_appearance(settings, snapshot);
    settings.backend = snapshot.backend;
    settings.window_mode = snapshot.window_mode;
    settings.monitor = snapshot.monitor;
    settings.resolution = snapshot.resolution;
    settings.reflex = snapshot.reflex;
    settings.frame_generation = snapshot.frame_generation;
    settings.vsync = snapshot.vsync;
    settings.max_fps = snapshot.max_fps;
    settings.show_metrics = snapshot.show_metrics;
    settings.hd_content = snapshot.hd_content;
    settings.custom_fonts = snapshot.custom_fonts;
    settings.traffic_policy = snapshot.traffic_policy;
    settings.pursuit_options = snapshot.pursuit_options;
    settings.traffic = snapshot.traffic;
    settings.cop_share = snapshot.cop_share;
    settings.traffic_lights = snapshot.traffic_lights;
    settings.turn_signals = snapshot.turn_signals;
    settings.reflection_cube_size = snapshot.reflection_cube_size;
    settings.reflection_mirror_size = snapshot.reflection_mirror_size;
    settings.reflection_pow2 = snapshot.reflection_pow2;
    settings.mirror_tint = snapshot.mirror_tint;
    settings.reflection_extra = snapshot.reflection_extra;
    settings.fe_shadows = snapshot.fe_shadows;
    settings.motion_blur = snapshot.motion_blur;
    settings.motion_blur_strength = snapshot.motion_blur_strength;
    settings.render_scale = snapshot.render_scale;
    settings.upscaler = snapshot.upscaler;
    settings.upscale_sharpness = snapshot.upscale_sharpness;
    settings.upscale_quality = snapshot.upscale_quality;
    settings.ray_tracing = snapshot.ray_tracing;
    settings.tire_smoke = snapshot.tire_smoke;
    settings.skid_marks = snapshot.skid_marks;
    settings.smoke_quality = snapshot.smoke_quality;
    settings.collision_sparks = snapshot.collision_sparks;
    settings.spark_style = snapshot.spark_style;
    settings.speed_trails = snapshot.speed_trails;
    settings.speed_trail_style = snapshot.speed_trail_style;
    settings.exhaust_flames = snapshot.exhaust_flames;
    settings.enhanced_exhaust = snapshot.enhanced_exhaust;
    settings.enhanced_event_rings = snapshot.enhanced_event_rings;
    settings.enhanced_lamps = snapshot.enhanced_lamps;
    settings.exhaust_style = snapshot.exhaust_style;
    settings.enhanced_weather = snapshot.enhanced_weather;
    settings.backfire_style = snapshot.backfire_style;
    settings.spark_tuning = snapshot.spark_tuning;
    settings.tail_trail_style = snapshot.tail_trail_style;
}

pub(super) fn restore_appearance(settings: &mut Settings, snapshot: &Settings) {
    settings.detail = snapshot.detail;
    settings.appearance = snapshot.appearance;
    settings.graphics_preset = snapshot.graphics_preset;
    settings.car_shading = snapshot.car_shading;
    settings.shadows = snapshot.shadows;
    settings.reflections = snapshot.reflections;
    settings.reflection_extra.distance = snapshot.reflection_extra.distance;
    settings.reflection_cube_size = snapshot.reflection_cube_size;
    settings.texture_filtering = snapshot.texture_filtering;
    settings.rain_droplet_scale = snapshot.rain_droplet_scale;
    settings.road_reflections = snapshot.road_reflections;
    settings.road_reflection_resolution = snapshot.road_reflection_resolution;
    settings.ao = snapshot.ao;
    settings.ao_intensity = snapshot.ao_intensity;
    settings.ao_compare = snapshot.ao_compare;
    settings.ao_depth_mips = snapshot.ao_depth_mips;
    settings.ao_method = snapshot.ao_method;
    settings.post_tonemap = snapshot.post_tonemap;
    settings.post_bloom = snapshot.post_bloom;
    settings.post_aa = snapshot.post_aa;
    settings.visual_treatment = snapshot.visual_treatment;
}
