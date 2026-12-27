//! The sun's shadows: which system draws them, how sharp and how far, and the ray-traced ones near the camera.
use super::*;

const SIZES: [u32; 5] = [512, 1024, 2048, 4096, 8192];

pub(in crate::devtools::graphics_lab) fn show(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &Settings) {
    let d = profiles::defaults(settings).appearance.lighting;
    kit::needs(ui, lab.stats.supported, "Needs the native Vulkan or DX12 renderer.", |ui| {
        kit::heading(ui, "Sun");
        kit::toggle(ui, "Sun shadows", &mut lab.options.sun_shadows, d.sun_shadows, "");
        kit::needs(ui, lab.options.sun_shadows, "Turn on Sun shadows.", |ui| system(ui, lab, &d));
        let help = "The dark blobs the original draws under cars and props.";
        kit::toggle(ui, "Original blob shadows", &mut lab.options.original_shadows, d.original_shadows, help);
        contact(ui, lab, settings, &d);
        kit::heading(ui, "Ray tracing");
        kit::needs(ui, lab.ray_reflections_available, "Needs a session started with ray tracing.", |ui| {
            rays(ui, lab, &d)
        });
        kit::group(ui, "Shadow cascades", |ui| {
            let ready = lab.options.sun_shadows && lab.options.shadow_projection.is_none();
            kit::needs(ui, ready, "For the cascade shadow system.", |ui| cascades(ui, lab, &d));
        });
    });
}

fn system(ui: &mut egui::Ui, lab: &mut GraphicsLab, d: &RenderExperiments) {
    let mut original = lab.options.shadow_projection.is_some();
    let help = "Original PC is one map fitted to the view, not complete yet. Cascades are sharp near the car and reach farther.";
    let name = |original: &bool| match original {
        true => "Original PC".to_owned(),
        false => "Cascades".to_owned(),
    };
    if kit::pick_named(ui, "Shadow system", &mut original, &[true, false], d.shadow_projection.is_some(), name, help) {
        dependencies::select_shadow_system(&mut lab.options, original);
    }
    let o = &mut lab.options;
    let pixels = |size: &u32| format!("{size} px");
    let help = "Pixels a side of each shadow map.";
    kit::pick_named(ui, "Shadow resolution", &mut o.shadow_resolution, &SIZES, d.shadow_resolution, pixels, help);
    if o.shadow_projection.is_some() {
        return;
    }
    if o.wide_shadow_detail {
        o.shadow_detail_resolution = o.shadow_detail_resolution.max(o.shadow_resolution);
        let sizes: Vec<_> = SIZES.into_iter().filter(|size| *size >= o.shadow_resolution).collect();
        let default = d.shadow_detail_resolution.max(o.shadow_resolution);
        let help = "Pixels of the two maps nearest the camera. 8192 uses 640 MiB.";
        kit::pick_named(ui, "Near cascade resolution", &mut o.shadow_detail_resolution, &sizes, default, pixels, help);
    }
    let far = |on: bool, scale: f32| match on {
        true => scale,
        false => 1.0,
    };
    let mut reach = far(o.far_shadows, o.far_shadow_scale);
    let help = format!("Shadows reach {:.0} m, sharp ones {:.0} m.", o.shadow_distance * reach, o.shadow_distance);
    let default = far(d.far_shadows, d.far_shadow_scale);
    if kit::slider(ui, "Shadow distance", &mut reach, 1.0..=5.0, default, Fmt::TIMES, &help) {
        o.far_shadows = reach > 1.01;
        o.far_shadow_scale = reach;
    }
    let help = "Sharp where a shadow touches, soft farther away.";
    kit::toggle(ui, "Soft shadows", &mut o.soft_shadows, d.soft_shadows, help);
}

fn contact(ui: &mut egui::Ui, lab: &mut GraphicsLab, settings: &Settings, d: &RenderExperiments) {
    let o = &mut lab.options;
    let projected = o.sun_shadows && o.shadow_projection.is_some();
    let car = dependencies::for_selection(settings.car_shading, o.original_world_materials, projected).contact_car;
    let mut help = "Fine shade where things meet, too small for the shadow maps.".to_owned();
    if car != dependencies::ContactCar::Direct {
        help.push_str(" Cars in the Original PC look do not get it.");
    }
    kit::toggle(ui, "Contact shadows", &mut o.contact_shadows, d.contact_shadows, &help);
    if !o.contact_shadows {
        return;
    }
    let help = "Longer and finer, with 60 samples towards the sun. The reach does not apply.";
    kit::toggle(ui, "Screen-space shadows", &mut o.screen_space_shadows, d.screen_space_shadows, help);
    kit::needs(ui, !o.screen_space_shadows, "Screen-space shadows set their own length.", |ui| {
        kit::slider(ui, "Contact shadow length", &mut o.contact_length, 0.05..=0.8, d.contact_length, Fmt::METRES, "");
    });
}

fn cascades(ui: &mut egui::Ui, lab: &mut GraphicsLab, d: &RenderExperiments) {
    let separate = lab.caps.is_some_and(|caps| caps.separate_shadow_casters);
    let o = &mut lab.options;
    let help = "Keeps the two nearest maps sharp over a wider area, with a resolution of their own.";
    kit::toggle(ui, "Wide near cascades", &mut o.wide_shadow_detail, d.wide_shadow_detail, help);
    let help = "Twice the detail right around the car, over half the area.";
    kit::toggle(ui, "Tight near cascade", &mut o.near_shadow_focus, d.near_shadow_focus, help);
    kit::slider(ui, "Near shadow distance", &mut o.shadow_distance, 40.0..=320.0, d.shadow_distance, Fmt::METRES, "");
    kit::slider(ui, "Shadow filter width", &mut o.shadow_filter, 0.0..=3.0, d.shadow_filter, Fmt::NUMBER, "");
    let help = "The apparent size of the sun: larger is softer.";
    kit::slider(ui, "Sun angular radius", &mut o.sun_angle, 0.0..=2.0, d.sun_angle, Fmt::unit("°"), help);
    let help = "Fills gaps in wide soft edges. Costs some GPU time.";
    kit::toggle(ui, "Dense penumbra filter", &mut o.dense_shadow_filter, d.dense_shadow_filter, help);
    let help = "Averages two frames to calm shimmering edges. Not used with RT shadows.";
    kit::toggle(ui, "Temporal cascade filtering", &mut o.cascade_temporal, d.cascade_temporal, help);
    let help = "Keeps the maps of still scenery while the camera and the sun stand still.";
    kit::toggle(ui, "Cache static shadows", &mut o.cached_shadows, d.cached_shadows, help);
    kit::needs(ui, separate, "This renderer draws them together.", |ui| {
        let help = "Leaves out the shadows of scenery smaller than this. 0 keeps all.";
        let value = &mut o.shadow_caster_min_radius;
        kit::slider(ui, "Minimum caster size", value, 0.0..=5.0, d.shadow_caster_min_radius, Fmt::METRES, help);
    });
}

fn rays(ui: &mut egui::Ui, lab: &mut GraphicsLab, d: &RenderExperiments) {
    let o = &mut lab.options;
    let help = "Traced shadows near the camera, shadow maps farther away.";
    kit::toggle(ui, "RT sun shadows", &mut o.ray_sun_shadows, d.ray_sun_shadows, help);
    kit::needs(ui, o.ray_sun_shadows, "Turn on RT sun shadows.", |ui| {
        let help = "Samples the whole sun: tight where a shadow starts, wide far from what casts it.";
        kit::toggle(ui, "RT soft shadows", &mut o.ray_soft_shadows, d.ray_soft_shadows, help);
        kit::group(ui, "RT shadow details", |ui| {
            let soft = o.ray_soft_shadows;
            kit::needs(ui, soft, "For soft RT shadows.", |ui| soft_rays(ui, o, d));
            let help = "How far from the camera surfaces get traced shadows. The last fifth blends into the maps.";
            kit::slider(ui, "RT range", &mut o.ray_shadow_range, 10.0..=240.0, d.ray_shadow_range, Fmt::METRES, help);
            let help = "How far towards the sun a ray looks for something in the way.";
            kit::slider(
                ui,
                "RT ray length",
                &mut o.ray_shadow_length,
                40.0..=800.0,
                d.ray_shadow_length,
                Fmt::METRES,
                help,
            );
            let help = "Less gives speckled surfaces, more lifts shadows off what casts them.";
            let mut millimetres = o.ray_shadow_bias * 1000.0;
            let fmt = Fmt::unit(" mm");
            if kit::slider(ui, "RT ray bias", &mut millimetres, 1.0..=50.0, d.ray_shadow_bias * 1000.0, fmt, help) {
                o.ray_shadow_bias = millimetres / 1000.0;
            }
            let help = "Halves the near shadow maps while rays draw those shadows. Glass, leaf edges and reflections can lose detail.";
            kit::toggle(
                ui,
                "Reduced shadow maps with RT",
                &mut o.ray_shadow_atlas_budget,
                d.ray_shadow_atlas_budget,
                help,
            );
        });
    });
}

fn soft_rays(ui: &mut egui::Ui, o: &mut RenderExperiments, d: &RenderExperiments) {
    let help = "2 can show grain, 4 is the normal choice.";
    kit::pick(ui, "RT rays per pixel", &mut o.ray_shadow_samples, &[2, 4, 8, 16], d.ray_shadow_samples, help);
    let help = "Traces at half resolution, then again in full only along the edges.";
    kit::toggle(ui, "Adaptive RT resolution", &mut o.ray_shadow_adaptive, d.ray_shadow_adaptive, help);
    kit::needs(ui, !o.ray_shadow_adaptive, "Adaptive RT resolution sets it.", |ui| {
        let name = |percent: &u32| format!("{percent}%");
        let value = &mut o.ray_shadow_resolution;
        let help = "50% traces a quarter of the pixels.";
        kit::pick_named(ui, "RT resolution", value, &[50, 100], d.ray_shadow_resolution, name, help);
    });
    let help = "Hides the grain. 0 also turns off the averaging of two frames.";
    kit::slider(ui, "RT spatial filter", &mut o.ray_shadow_filter, 0.0..=2.0, d.ray_shadow_filter, Fmt::NUMBER, help);
    kit::toggle(ui, "RT temporal filter", &mut o.ray_shadow_temporal, d.ray_shadow_temporal, "Calmer edges.");
}
