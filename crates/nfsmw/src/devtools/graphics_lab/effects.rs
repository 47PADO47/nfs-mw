//! Particle and camera effects are independent of visual style and quality presets.
use super::kit::{self, Fmt};
use super::{GraphicsLab, PageSetting, Setting, rule};
use crate::settings::{
    BlurStyle, CarShading, RendererKind, Settings, SmokeQuality, SparkStyle, SpeedTrailStyle, TailPreview,
    TailTrailStyle, TrailPreset, TrailShape,
};

pub(super) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &mut Settings) {
    let d = super::profiles::defaults(settings);
    let native = settings.renderer == RendererKind::Blackbox;
    kit::heading(ui, "Tires");
    kit::toggle(ui, "Tire smoke", &mut settings.tire_smoke, d.tire_smoke, "");
    rule(ui, lab.missing(settings, Setting::SmokeQuality), |ui| {
        let all = [SmokeQuality::Standard, SmokeQuality::High];
        kit::pick(ui, "Smoke quality", &mut settings.smoke_quality, &all, d.smoke_quality, "");
    });
    kit::toggle(ui, "Skid marks", &mut settings.skid_marks, d.skid_marks, "");
    kit::heading(ui, "Collisions");
    kit::toggle(ui, "Collision sparks", &mut settings.collision_sparks, d.collision_sparks, "");
    kit::needs(ui, settings.collision_sparks, "Collision sparks is off.", |ui| sparks(ui, settings, &d));
    kit::heading(ui, "Exhaust and lights");
    kit::toggle(ui, "Exhaust flames", &mut settings.exhaust_flames, d.exhaust_flames, "");
    kit::needs(ui, settings.exhaust_flames && native, "Needs exhaust flames and the native renderer.", |ui| {
        let help = "Fuller flames, with the styles set per car on the Cars panel.";
        kit::toggle(ui, "Enhanced exhaust", &mut settings.enhanced_exhaust, d.enhanced_exhaust, help);
    });
    kit::needs(ui, settings.car_shading == CarShading::Glossy, "Needs Enhanced car lighting.", |ui| {
        kit::toggle(
            ui,
            "Enhanced vehicle lights",
            &mut settings.enhanced_lamps,
            d.enhanced_lamps,
            "Lenses with depth and glow.",
        );
    });
    kit::heading(ui, "Speed");
    kit::needs(ui, native, "Needs the native renderer.", |ui| {
        let help = "Use each cutscene camera’s focus distance to soften the foreground and background.";
        kit::toggle(ui, "Depth of field", &mut settings.scene_depth_of_field, d.scene_depth_of_field, help);
    });
    motion_blur(ui, lab, settings, &d);
    kit::toggle(ui, "Speed trails", &mut settings.speed_trails, d.speed_trails, "Streaks past the car at high speed.");
    kit::needs(ui, settings.speed_trails, "Speed trails is off.", |ui| {
        let all = [SpeedTrailStyle::Streaks, SpeedTrailStyle::Car];
        kit::pick(ui, "Speed trail style", &mut settings.speed_trail_style, &all, d.speed_trail_style, "");
    });
    tail_trails(ui, &mut settings.tail_trail_style, &d.tail_trail_style, &mut lab.tail_preview);
    kit::heading(ui, "World");
    kit::pick(
        ui,
        "GPS guidance",
        &mut settings.gps_guidance,
        &crate::settings::GpsGuidance::ALL,
        d.gps_guidance,
        "Choose the driving cues. Off keeps your destination on the map.",
    );
    kit::toggle(
        ui,
        "Race checkpoints on map",
        &mut settings.race_checkpoints,
        d.race_checkpoints,
        "Mark the next race gate on the minimap and world map. Speed traps keep their camera icons.",
    );
    kit::needs(ui, native, "Needs the native renderer.", |ui| {
        let help = "Race, shop and safehouse markers glow as soft rings on the ground.";
        kit::toggle(ui, "Enhanced event markers", &mut settings.enhanced_event_rings, d.enhanced_event_rings, help);
    });
}

/// Every effect back to its default.
pub(super) fn reset(settings: &mut Settings, d: &Settings) {
    settings.tire_smoke = d.tire_smoke;
    settings.smoke_quality = d.smoke_quality;
    settings.skid_marks = d.skid_marks;
    settings.collision_sparks = d.collision_sparks;
    settings.spark_style = d.spark_style;
    settings.spark_tuning = d.spark_tuning;
    settings.exhaust_flames = d.exhaust_flames;
    settings.enhanced_exhaust = d.enhanced_exhaust;
    settings.enhanced_lamps = d.enhanced_lamps;
    settings.motion_blur = d.motion_blur;
    settings.motion_blur_strength = d.motion_blur_strength;
    settings.modern_blur = d.modern_blur;
    settings.speed_trails = d.speed_trails;
    settings.speed_trail_style = d.speed_trail_style;
    settings.tail_trail_style = d.tail_trail_style;
    settings.enhanced_event_rings = d.enhanced_event_rings;
    settings.race_checkpoints = d.race_checkpoints;
    settings.gps_guidance = d.gps_guidance;
    settings.scene_depth_of_field = d.scene_depth_of_field;
}

fn motion_blur(ui: &mut egui::Ui, lab: &GraphicsLab, settings: &mut Settings, d: &Settings) {
    blur_style(ui, settings, d);
    rule(ui, lab.missing_page(settings, PageSetting::MotionBlurStrength), |ui| match settings.blur_style() {
        BlurStyle::Modern => {
            let (blur, usual) = (&mut settings.modern_blur, &d.modern_blur);
            let help = "How long the streaks are. Full is a shutter of 1/60 second at any frame rate.";
            kit::slider(ui, "Motion blur strength", &mut blur.strength, 0.0..=1.0, usual.strength, Fmt::NUMBER, help);
            let help = "How much looking round and turning blur the picture. Travel always counts in full.";
            let turns = &mut blur.camera_turns;
            kit::slider(ui, "Camera rotation blur", turns, 0.0..=1.0, usual.camera_turns, Fmt::NUMBER, help);
        }
        _ => {
            let value = &mut settings.motion_blur_strength;
            kit::slider(ui, "Motion blur strength", value, 0.0..=2.0, d.motion_blur_strength, Fmt::TIMES, "");
        }
    });
}

/// The choice between the blurs, as on the Video page.
pub(super) fn blur_style(ui: &mut egui::Ui, settings: &mut Settings, d: &Settings) {
    let mut style = settings.blur_style();
    let help =
        "Original smears the edges of the picture. Modern streaks what really moves past and keeps your car sharp.";
    if kit::pick(ui, "Motion blur", &mut style, &BlurStyle::ALL, d.blur_style(), help) {
        settings.set_blur_style(style);
    }
}

fn sparks(ui: &mut egui::Ui, settings: &mut Settings, d: &Settings) {
    let all = [SparkStyle::OriginalPc, SparkStyle::RestoredExperimental, SparkStyle::Enhanced];
    kit::pick(ui, "Spark style", &mut settings.spark_style, &all, d.spark_style, "");
    if settings.spark_style != SparkStyle::Enhanced {
        return;
    }
    kit::group(ui, "Spark details", |ui| {
        let (t, d) = (&mut settings.spark_tuning, &d.spark_tuning);
        for (value, default, label) in [
            (&mut t.impact, d.impact, "Crash sparks"),
            (&mut t.scrape, d.scrape, "Scrape sparks"),
            (&mut t.length, d.length, "Spark length"),
            (&mut t.brightness, d.brightness, "Spark brightness"),
            (&mut t.light, d.light, "Light on the road"),
        ] {
            kit::slider(ui, label, value, 0..=200, default, Fmt::PERCENT, "");
        }
    });
}

fn tail_trails(ui: &mut egui::Ui, style: &mut TailTrailStyle, d: &TailTrailStyle, preview: &mut Option<TailPreview>) {
    kit::heading(ui, "Nitrous light trails");
    kit::toggle(
        ui,
        "Nitrous light trails",
        &mut style.enabled,
        d.enabled,
        "Behind the rear lamps while nitrous burns.",
    );
    kit::needs(ui, style.enabled, "Nitrous light trails is off.", |ui| {
        let help = "Curved ribbons behind each lamp. Off: the original's flares.";
        kit::toggle(ui, "Enhanced trails", &mut style.enhanced, d.enhanced, help);
        if !style.enhanced {
            return;
        }
        let presets = [TrailPreset::EnhancedMw, TrailPreset::LongExposure, TrailPreset::Pursuit];
        if let Some(at) = kit::buttons(ui, "Trail look", &["Enhanced", "Long", "Pursuit"], "Sets the details below.") {
            *style = presets[at].apply(*style);
        }
        let mut shown = preview.is_some();
        let help = "Shows the trail on your car now, with the world paused. Ends when this panel closes.";
        if kit::toggle(ui, "Preview", &mut shown, None, help) {
            *preview = shown.then(TailPreview::default);
        }
        if let Some(value) = preview {
            kit::toggle(ui, "Loop preview", &mut value.cycle, None, "");
            kit::slider(ui, "Preview speed", &mut value.speed_kmh, 10..=400, None, Fmt::unit(" km/h"), "");
            kit::slider(ui, "Preview corner", &mut value.bend, -100..=100, None, Fmt::PERCENT, "Left to right.");
        }
        kit::group(ui, "Trail details", |ui| trail_details(ui, style, d));
    });
}

fn trail_details(ui: &mut egui::Ui, style: &mut TailTrailStyle, d: &TailTrailStyle) {
    kit::pick(ui, "Trail shape", &mut style.shape, &[TrailShape::Ribbon, TrailShape::FlareRibbon], d.shape, "");
    kit::toggle(ui, "Match lamp size", &mut style.follow_lamp, d.follow_lamp, "");
    for (value, default, label, help) in [
        (&mut style.length, d.length, "Length", "How far a trail reaches: 100% is 6 m at most."),
        (&mut style.exposure, d.exposure, "Exposure", "How long a trail stays: more of a corner."),
        (&mut style.width, d.width, "Width", ""),
        (&mut style.brightness, d.brightness, "Brightness", ""),
        (&mut style.glow, d.glow, "Trail bloom", ""),
        (&mut style.softness, d.softness, "Softness", ""),
        (&mut style.turbulence, d.turbulence, "Shimmer", ""),
        (&mut style.lamp_bloom, d.lamp_bloom, "Lamp bloom", ""),
        (&mut style.lamp_glow, d.lamp_glow, "Nitrous lamp glow", ""),
        (&mut style.head_size, d.head_size, "Lamp head size", "At the lamp."),
        (&mut style.engagement, d.engagement, "Boost engagement", ""),
        (&mut style.speed_response, d.speed_response, "Speed response", ""),
    ] {
        kit::slider(ui, label, value, 0..=200, default, Fmt::PERCENT, help);
    }
    kit::colour(ui, "Tint", &mut style.tint, d.tint, "");
}
