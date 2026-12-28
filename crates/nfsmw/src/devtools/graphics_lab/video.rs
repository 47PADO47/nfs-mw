//! Window, pacing and reconstruction controls; renderer selection stays in Video options.
use super::kit::{self, Fmt};
use super::{GraphicsLab, profiles};
use crate::frontend::renderer_options::{quality_choice, upscaler_choice, upscaler_name};
use crate::settings::appearance::reconstruction::ReconstructionPreset;
use crate::settings::{Monitor, RenderScale, Resolution, Settings, UpscaleMode, UpscaleQuality, WindowMode};

/// The sizes offered for the output, beside the monitor's own.
const SIZES: [(u32, u32); 11] = [
    (1280, 720),
    (1600, 900),
    (1920, 1080),
    (1920, 1200),
    (2560, 1440),
    (2560, 1600),
    (3440, 1440),
    (3840, 2160),
    (5120, 1440),
    (5120, 2160),
    (7680, 4320),
];

pub(super) fn show(ui: &mut egui::Ui, lab: &GraphicsLab, settings: &mut Settings) {
    let d = crate::settings::look::standard();
    kit::heading(ui, "Upscaling");
    upscaling(ui, lab, settings, &d);
    kit::heading(ui, "Frame rate");
    pacing(ui, lab, settings, &d);
    kit::heading(ui, "Window");
    window(ui, lab, settings, &d);
    super::display::show(ui, lab.display, settings);
}

fn window(ui: &mut egui::Ui, lab: &GraphicsLab, settings: &mut Settings, d: &Settings) {
    let modes = [WindowMode::Windowed, WindowMode::Borderless, WindowMode::Exclusive];
    kit::pick(ui, "Window mode", &mut settings.window_mode, &modes, d.window_mode, "Borderless uses the desktop size.");
    let mut monitors =
        vec![Monitor::Current, Monitor::Primary, Monitor::Index(0), Monitor::Index(1), Monitor::Index(2)];
    if !monitors.contains(&settings.monitor) {
        monitors.push(settings.monitor);
    }
    let name = |monitor: &Monitor| match monitor {
        Monitor::Current => "Current".to_owned(),
        Monitor::Primary => "Primary".to_owned(),
        Monitor::Index(index) => format!("Monitor {}", index + 1),
    };
    kit::pick_named(ui, "Monitor", &mut settings.monitor, &monitors, d.monitor, name, "Where the window opens.");
    let mut sizes = vec![Resolution::Native];
    sizes.extend(SIZES.map(|(width, height)| Resolution::Pixels { width, height }));
    if !sizes.contains(&settings.resolution) {
        sizes.push(settings.resolution);
    }
    let help = "The size of the picture and the menus. Exclusive mode needs a size the monitor has.";
    let name = |size: &Resolution| resolution_label(*size);
    kit::pick_named(ui, "Resolution", &mut settings.resolution, &sizes, d.resolution, name, help);
    if let Resolution::Pixels { width, height } = &mut settings.resolution {
        kit::group(ui, "Custom size", |ui| {
            kit::slider(ui, "Width", width, 160..=16384, None, Fmt::unit(" px"), "");
            kit::slider(ui, "Height", height, 160..=16384, None, Fmt::unit(" px"), "");
        });
    }
    if super::view::blackbox(lab, settings) {
        let help = "Applies after a restart: save first. DLSS works on both Vulkan and DX12.";
        kit::pick(ui, "Graphics API", &mut settings.backend, &blackbox_gfx::GraphicsApi::ALL, d.backend, help);
    }
    let [ow, oh] = lab.output_size;
    let [rw, rh] = lab.render_size;
    if ow > 0 && oh > 0 {
        kit::stat(ui, "Rendering", &format!("{rw} × {rh} → {ow} × {oh}"));
    }
}

fn pacing(ui: &mut egui::Ui, lab: &GraphicsLab, settings: &mut Settings, d: &Settings) {
    kit::toggle(ui, "VSync", &mut settings.vsync, d.vsync, "Waits for the monitor. Off for frame generation.");
    kit::needs(ui, !settings.vsync, "Turn VSync off first.", |ui| {
        let mut limits: Vec<_> = ["unlocked", "30", "60", "90", "120", "144", "165", "240", "360"]
            .map(|v| v.parse().expect("frame limit"))
            .into();
        if !limits.contains(&settings.max_fps) {
            limits.push(settings.max_fps);
        }
        kit::pick(ui, "Frame limit", &mut settings.max_fps, &limits, d.max_fps, "Frames a second at most.");
    });
    let generated = lab.latency.max_generated_frames;
    let ready = generated > 0 && !settings.vsync;
    kit::needs(ui, ready, "Needs VSync off, and DLSS or FSR 3 frame generation on this card.", |ui| {
        let modes: Vec<_> =
            crate::settings::FrameGeneration::ALL.into_iter().filter(|mode| mode.0 <= generated).collect();
        let help = "Puts frames between the rendered ones. The performance overlay shows both rates.";
        kit::pick(ui, "Frame generation", &mut settings.frame_generation, &modes, d.frame_generation, help);
    });
    let forced = settings.frame_generation.0 > 0;
    kit::needs(
        ui,
        lab.latency.reflex_available && !forced,
        "Always on with frame generation; needs an NVIDIA card.",
        |ui| {
            let mut shown = match forced && settings.reflex == crate::settings::ReflexMode::Off {
                true => crate::settings::ReflexMode::On,
                false => settings.reflex,
            };
            let help = "Shortens the time from a press to the picture.";
            kit::pick(ui, "NVIDIA Reflex", &mut shown, &crate::settings::ReflexMode::ALL, d.reflex, help);
            if !forced {
                settings.reflex = shown;
            }
        },
    );
}

fn upscaling(ui: &mut egui::Ui, lab: &GraphicsLab, settings: &mut Settings, d: &Settings) {
    let offered = upscalers(lab.caps.as_ref());
    let help = "Renders fewer pixels and builds the full picture from them. DLSS and FSR 3 also smooth the edges.";
    let run = |settings: &Settings| lab.caps.map_or(*settings, |caps| settings.effective(&caps));
    let auto = run(&Settings { upscaler: UpscaleMode::Auto, ..*settings });
    let name = |upscaler: &UpscaleMode| upscaler_choice(*upscaler, &auto);
    kit::pick_named(ui, "Upscaler", &mut settings.upscaler, &offered, d.upscaler, name, help);
    let running = run(settings);
    let chosen = lab.caps.map_or(*settings, |caps| settings.with_upscaler(&caps)).upscaler;
    if !offered.contains(&settings.upscaler) {
        let (asked, runs) = (upscaler_name(settings.upscaler), upscaler_name(running.upscaler));
        kit::warn(ui, &format!("{asked} is not available here; {runs} runs instead."));
    }
    let temporal = chosen.upscaler().is_temporal();
    kit::needs(ui, temporal, "For DLSS and FSR 3.", |ui| {
        let help = "How many pixels are rendered. Auto goes by the resolution. Native renders them all (DLAA with DLSS). High frame rate cost: about a third more work from Performance to Quality.";
        let all = &UpscaleQuality::ALL;
        let output = Some(lab.output_size).filter(|[width, height]| *width > 0 && *height > 0);
        let name = |quality: &UpscaleQuality| quality_choice(*quality, &running, output);
        kit::pick_named(ui, "Upscale quality", &mut settings.upscale_quality, all, d.upscale_quality, name, help);
    });
    let dlss = chosen == UpscaleMode::Dlss;
    kit::needs(ui, dlss, "For DLSS.", |ui| {
        let help = "Auto follows NVIDIA's choice for each quality. Hardly any frame rate cost. The NVIDIA app can overrule it.";
        let model = &mut settings.appearance.dlss_model;
        let all = &crate::settings::appearance::DlssModel::ALL;
        kit::pick(ui, "DLSS model", model, all, d.appearance.dlss_model, help);
    });
    if super::view::blackbox(lab, settings) {
        ray_reconstruction(ui, lab, settings, d);
    }
    kit::needs(ui, !running.upscaler.upscaler().is_temporal(), "The upscaler smooths the edges itself.", |ui| {
        use crate::settings::PostAa;
        let default = profiles::defaults(settings).post_aa;
        let help = "Smooths edges in the finished picture.";
        kit::pick(
            ui,
            "Anti-aliasing",
            &mut settings.post_aa,
            &[PostAa::Off, PostAa::Fxaa, PostAa::Smaa],
            default,
            help,
        );
    });
    let scaled = matches!(chosen, UpscaleMode::Bilinear | UpscaleMode::Fsr1);
    kit::needs(ui, scaled, "For the bilinear and FSR 1 upscalers.", |ui| {
        let mut scale = settings.render_scale.percent();
        let help = "Above 100% renders more pixels than the screen has.";
        if kit::slider(ui, "Render scale", &mut scale, 50..=200, d.render_scale.percent(), Fmt::PERCENT, help) {
            settings.render_scale = RenderScale::new(scale).expect("bounded scale");
        }
    });
    let sharpens = matches!(running.upscaler, UpscaleMode::Fsr1 | UpscaleMode::Fsr3);
    kit::needs(ui, sharpens, "For FSR.", |ui| {
        let value = &mut settings.upscale_sharpness.0;
        kit::slider(ui, "Sharpening", value, 0..=100, d.upscale_sharpness.0, Fmt::PERCENT, "");
    });
}

/// What Ray Reconstruction still needs before it can run.
fn reconstruction_needs(lab: &GraphicsLab, settings: &Settings) -> Option<&'static str> {
    if !lab.stats.ray_reconstruction {
        return Some("Ray Reconstruction needs an RTX card and the DLSS files beside the game.");
    }
    if lab.caps.map_or(*settings, |caps| settings.with_upscaler(&caps)).upscaler != UpscaleMode::Dlss {
        return Some("Ray Reconstruction needs DLSS as the upscaler.");
    }
    if !lab.options.ray_sun_shadows {
        return Some("Ray Reconstruction needs RT sun shadows, on the Advanced page.");
    }
    None
}

/// Ray Reconstruction beside the DLSS model it replaces, with the reason when it cannot run.
fn ray_reconstruction(ui: &mut egui::Ui, lab: &GraphicsLab, settings: &mut Settings, d: &Settings) {
    let missing = reconstruction_needs(lab, settings);
    let default = &d.appearance.ray_reconstruction;
    let chosen = &mut settings.appearance.ray_reconstruction;
    kit::needs(ui, missing.is_none(), missing.unwrap_or_default(), |ui| {
        let help = "DLSS removes the noise of the shadow rays while it upscales, in place of the shadow filters. High frame rate cost.";
        kit::toggle(ui, "Ray Reconstruction", &mut chosen.enabled, default.enabled, help);
        kit::group(ui, "Ray Reconstruction details", |ui| {
            let all = &ReconstructionPreset::ALL;
            kit::pick(
                ui,
                "Ray Reconstruction preset",
                &mut chosen.preset,
                all,
                default.preset,
                "Auto follows NVIDIA's choice.",
            );
            kit::pick(ui, "Sun rays per pixel", &mut chosen.rays, &[1, 2, 4, 8], default.rays, "");
        });
    });
}

pub(super) fn upscalers(caps: Option<&blackbox_gfx::Capabilities>) -> Vec<UpscaleMode> {
    [
        UpscaleMode::Auto,
        UpscaleMode::Off,
        UpscaleMode::Bilinear,
        UpscaleMode::Fsr1,
        UpscaleMode::Fsr3,
        UpscaleMode::Fsr4,
        UpscaleMode::Dlss,
    ]
    .into_iter()
    .filter(|mode| {
        matches!(mode, UpscaleMode::Auto | UpscaleMode::Off)
            || caps.is_some_and(|c| c.upscalers.contains(mode.upscaler()))
    })
    .collect()
}

pub(super) fn reset(settings: &mut Settings) {
    let defaults = crate::settings::look::standard();
    settings.window_mode = defaults.window_mode;
    settings.monitor = defaults.monitor;
    settings.resolution = defaults.resolution;
    settings.vsync = defaults.vsync;
    settings.max_fps = defaults.max_fps;
    settings.reflex = defaults.reflex;
    settings.frame_generation = defaults.frame_generation;
    settings.upscaler = defaults.upscaler;
    settings.upscale_quality = defaults.upscale_quality;
    settings.appearance.dlss_model = defaults.appearance.dlss_model;
    settings.appearance.ray_reconstruction = defaults.appearance.ray_reconstruction;
    settings.render_scale = defaults.render_scale;
    settings.upscale_sharpness = defaults.upscale_sharpness;
    settings.post_aa = super::profiles::defaults(settings).post_aa;
}

fn resolution_label(resolution: Resolution) -> String {
    match resolution {
        Resolution::Native => "Desktop / monitor native".into(),
        value => value.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ray_reconstruction_names_what_is_missing_and_resets_with_video() {
        let mut settings = Settings::from(crate::settings::Partial::default());
        settings.upscaler = UpscaleMode::Off;
        let mut lab = GraphicsLab::default();
        assert!(reconstruction_needs(&lab, &settings).is_some_and(|text| text.contains("RTX card")));
        lab.stats.ray_reconstruction = true;
        assert!(reconstruction_needs(&lab, &settings).is_some_and(|text| text.contains("upscaler")));
        settings.upscaler = UpscaleMode::Dlss;
        assert!(reconstruction_needs(&lab, &settings).is_some_and(|text| text.contains("RT sun shadows")));
        lab.options.ray_sun_shadows = true;
        assert_eq!(reconstruction_needs(&lab, &settings), None);
        settings.appearance.ray_reconstruction.enabled = true;
        settings.appearance.ray_reconstruction.preset = ReconstructionPreset::D;
        reset(&mut settings);
        assert_eq!(settings.appearance.ray_reconstruction, Default::default());
    }

    #[test]
    fn moving_aa_to_video_keeps_look_reset_and_calibration_independent() {
        let mut settings = Settings::from(crate::settings::Partial::default());
        settings.post_aa = crate::settings::PostAa::Smaa;
        settings.appearance.display.ui_white_nits = 150.0;
        let mut lab = GraphicsLab { tab: super::super::profiles::Tab::Look, ..Default::default() };
        super::super::profiles::reset(&mut lab, &mut settings);
        assert_eq!(settings.post_aa, crate::settings::PostAa::Smaa);
        assert_eq!(settings.appearance.display.ui_white_nits, 150.0);
        lab.tab = super::super::profiles::Tab::Video;
        let expected_aa = super::super::profiles::defaults(&settings).post_aa;
        super::super::profiles::reset(&mut lab, &mut settings);
        assert_eq!(settings.post_aa, expected_aa);
        assert_eq!(settings.appearance.display.ui_white_nits, 150.0, "display has its own reset");
    }
    #[test]
    fn output_native_is_named_as_the_monitor_size() {
        assert_eq!(resolution_label(Resolution::Native), "Desktop / monitor native");
    }
}
