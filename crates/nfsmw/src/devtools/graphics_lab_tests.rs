use super::kit::driver;
use super::*;

#[test]
fn section_resets_keep_optional_render_paths_in_their_own_sections() {
    let mut settings = Settings::from(crate::settings::Partial::default());
    settings.renderer = crate::settings::RendererKind::Blackbox;
    let mut lab = GraphicsLab::default();
    lab.options.cached_reflections = true;
    lab.options.screen_reflections = true;
    lab.options.cached_shadows = true;
    for tab in [profiles::Tab::Lighting, profiles::Tab::Materials] {
        lab.tab = tab;
        profiles::reset(&mut lab, &mut settings);
        assert!(lab.options.cached_reflections && lab.options.screen_reflections && lab.options.cached_shadows);
    }
    lab.tab = profiles::Tab::Shadows;
    profiles::reset(&mut lab, &mut settings);
    assert!(lab.options.cached_reflections && lab.options.screen_reflections);
    assert!(!lab.options.cached_shadows);
    lab.options.cached_shadows = true;
    lab.tab = profiles::Tab::Reflections;
    profiles::reset(&mut lab, &mut settings);
    assert!(!lab.options.cached_reflections && !lab.options.screen_reflections);
    assert!(lab.options.cached_shadows);
}

#[test]
fn panel_stays_interactive_when_renderer_requests_mouse_capture_after_startup() {
    let mut lab = GraphicsLab { open: true, ..Default::default() };
    let mut capture = MouseCapture(false);
    let mut focus = UiFocus(false);
    lab.sync_focus(&mut capture, &mut focus);
    capture.0 = true;
    lab.sync_focus(&mut capture, &mut focus);
    assert!(!capture.0 && focus.0);
    lab.open = false;
    lab.sync_focus(&mut capture, &mut focus);
    assert!(capture.0 && !focus.0);
}

fn input_app() -> App {
    let mut app = App::new();
    app.insert_resource(GraphicsLab { open: false, ..Default::default() })
        .init_resource::<ButtonInput<KeyCode>>()
        .init_resource::<crate::devtools::Console>()
        .init_resource::<crate::garage::Overlay>()
        .insert_resource(MouseCapture(true))
        .insert_resource(UiFocus(false))
        .add_systems(PreUpdate, toggle);
    app
}

#[test]
fn f8_takes_mouse_and_controls_without_alt_and_escape_restores_them() {
    let mut app = input_app();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F8);
    app.update();
    assert!(app.world().resource::<GraphicsLab>().open);
    assert!(app.world().resource::<UiFocus>().0);
    assert!(!app.world().resource::<MouseCapture>().0);
    assert_eq!(throttle(&app), 0.0);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    app.update();
    assert!(app.world().resource::<UiFocus>().0, "no modifier needs to remain held");
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Escape);
    app.update();
    assert!(!app.world().resource::<GraphicsLab>().open);
    assert!(!app.world().resource::<UiFocus>().0);
    assert!(app.world().resource::<MouseCapture>().0);
    assert!(throttle(&app) > 0.9);
    assert!(!app.world().resource::<ButtonInput<KeyCode>>().just_pressed(KeyCode::Escape));
}

#[test]
fn switching_from_garage_to_f8_transfers_and_restores_the_original_capture() {
    let mut app = input_app();
    let mut capture = MouseCapture(true);
    let mut focus = UiFocus(false);
    app.world_mut().resource_mut::<crate::garage::Overlay>().set_open(true, &mut capture, &mut focus);
    app.insert_resource(capture).insert_resource(focus);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F8);
    app.update();
    assert!(!app.world().resource::<crate::garage::Overlay>().open);
    assert!(app.world().resource::<GraphicsLab>().open);
    assert!(app.world().resource::<UiFocus>().0);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F8);
    app.update();
    assert!(!app.world().resource::<UiFocus>().0);
    assert!(app.world().resource::<MouseCapture>().0);
}

fn throttle(app: &App) -> f32 {
    let mut actions = crate::input::ActionState::default();
    actions.update_for_test(
        &crate::input::Bindings::default(),
        &[KeyCode::KeyW],
        &[],
        app.world().resource::<UiFocus>().0,
    );
    actions.value(crate::input::Action::Throttle)
}

/// One pass of the panel, and what it painted.
pub(super) fn pass(
    ctx: &egui::Context,
    lab: &mut GraphicsLab,
    settings: &mut Settings,
    events: Vec<egui::Event>,
) -> Vec<egui::epaint::ClippedShape> {
    driver::pass(ctx, events, |ctx| show(ctx, lab, settings, &Default::default()))
}

pub(super) fn click(ctx: &egui::Context, lab: &mut GraphicsLab, settings: &mut Settings, label: &str) {
    driver::click(&mut |events| pass(ctx, lab, settings, events), label);
}

pub(super) fn choose(ctx: &egui::Context, lab: &mut GraphicsLab, settings: &mut Settings, row: &str, choice: &str) {
    driver::choose(&mut |events| pass(ctx, lab, settings, events), row, choice);
}

#[test]
fn real_panel_buttons_switch_presets_swap_and_restore_without_touching_gameplay() {
    let ctx = egui::Context::default();
    let mut lab = GraphicsLab {
        open: true,
        developer: true,
        stats: ExperimentStats { supported: true, ..Default::default() },
        ..Default::default()
    };
    let mut settings = Settings::from(crate::settings::Partial::default());
    let startup = settings;
    click(&ctx, &mut lab, &mut settings, "Lighting comparisons");
    choose(&ctx, &mut lab, &mut settings, "Layers", "Sun");
    assert!(lab.options.sun_shadows && !lab.options.far_shadows);
    assert!(lab.options.world_ambient);
    click(&ctx, &mut lab, &mut settings, "Shadows");
    assert_eq!(lab.options.shadow_resolution, 2048);
    assert!(!lab.options.original_shadows);
    click(&ctx, &mut lab, &mut settings, "Original blob shadows");
    assert!(lab.options.original_shadows);
    settings.post_aa = PostAa::Smaa;
    click(&ctx, &mut lab, &mut settings, "Store A");
    click(&ctx, &mut lab, &mut settings, "Overview");
    choose(&ctx, &mut lab, &mut settings, "Layers", "Coat");
    assert!(lab.options.contact_shadows && lab.options.clearcoat);
    settings.post_aa = PostAa::Off;
    click(&ctx, &mut lab, &mut settings, "Swap A/B");
    assert!(lab.options.sun_shadows && !lab.options.clearcoat);
    assert_eq!(settings.post_aa, PostAa::Smaa);
    click(&ctx, &mut lab, &mut settings, "Swap A/B");
    assert!(lab.options.clearcoat);
    assert_eq!(settings.post_aa, PostAa::Off);
    settings.hud = !startup.hud;
    click(&ctx, &mut lab, &mut settings, "As it was at the start");
    assert_eq!(lab.options, crate::settings::Appearance::default().lighting);
    assert_eq!(settings.post_aa, startup.post_aa);
    assert_eq!(settings.hud, !startup.hud);
}

#[test]
fn quality_shortcuts_only_apply_in_f8_and_restore_graphics_without_changing_driving() {
    use crate::settings::{CarShading, GraphicsPreset, Partial, Transmission};
    let mut app = input_app();
    let startup = Settings::from(Partial::default());
    app.insert_resource(startup).add_systems(PreUpdate, presets::hotkeys.after(toggle));
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Digit1);
    app.update();
    assert_eq!(app.world().resource::<Settings>().car_shading, startup.car_shading);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::F8);
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Digit1);
    app.update();
    assert_eq!(app.world().resource::<Settings>().graphics_preset, GraphicsPreset::Custom);
    assert_eq!(app.world().resource::<Settings>().car_shading, CarShading::Glossy);
    assert_eq!(app.world().resource::<GraphicsLab>().options.shadow_resolution, 1024);
    app.world_mut().resource_mut::<Settings>().transmission = Transmission::Manual;
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().reset_all();
    app.world_mut().resource_mut::<ButtonInput<KeyCode>>().press(KeyCode::Digit0);
    app.update();
    let result = app.world().resource::<Settings>();
    assert_eq!(result.car_shading, startup.car_shading);
    assert_eq!(result.render_scale, startup.render_scale);
    assert_eq!(result.transmission, Transmission::Manual);
}

#[test]
fn quality_buttons_change_cost_and_preserve_the_enhanced_art_treatment() {
    let ctx = egui::Context::default();
    let mut lab = GraphicsLab {
        open: true,
        developer: true,
        stats: ExperimentStats { supported: true, ..Default::default() },
        ..Default::default()
    };
    let mut settings = Settings::from(crate::settings::Partial::default());
    choose(&ctx, &mut lab, &mut settings, "Visual style", "Enhanced");
    choose(&ctx, &mut lab, &mut settings, "Graphics preset", "High");
    assert_eq!(lab.options.shadow_detail_resolution, 4096);
    assert!(lab.options.contact_shadows && lab.options.clearcoat && lab.options.soft_shadows);
    assert_eq!(settings.ao, AoQuality::High);
    assert_eq!(settings.post_tonemap, PostTonemap::Off);
    choose(&ctx, &mut lab, &mut settings, "Graphics preset", "Performance");
    assert_eq!(lab.options.shadow_resolution, 1024);
    assert!(!lab.options.contact_shadows && lab.options.clearcoat);
    assert_eq!(settings.ao, AoQuality::Low);
    assert_eq!(settings.post_tonemap, PostTonemap::Off);
}

#[test]
fn environment_buttons_select_time_rain_and_freeze_without_resetting_gameplay() {
    let ctx = egui::Context::default();
    let mut lab = GraphicsLab {
        open: true,
        environment: Some(crate::viewer::Environment { hour: 12.0, seconds_per_hour: 150.0, ..Default::default() }),
        ..Default::default()
    };
    let mut settings = Settings::from(crate::settings::Partial::default());
    settings.rain_amount.0 = 0;
    let camera = settings.camera_mode;
    on_weather(&ctx, &mut lab, &mut settings, "Time of day", "Sunset");
    assert_eq!(lab.environment_change.unwrap().hour, 18.0);
    on_weather(&ctx, &mut lab, &mut settings, "Freeze time", "");
    assert!(lab.options.freeze_sun);
    on_weather(&ctx, &mut lab, &mut settings, "Rain", "Heavy");
    assert!(settings.always_rain);
    assert_eq!(settings.rain_amount.0, 100);
    on_weather(&ctx, &mut lab, &mut settings, "Rain", "By weather");
    assert!(!settings.always_rain);
    assert_eq!(settings.camera_mode, camera);
    assert_eq!(lab.environment.unwrap().hour, 18.0);
    click(&ctx, &mut lab, &mut settings, "Overview");
    choose(&ctx, &mut lab, &mut settings, "Graphics preset", "High");
    assert!(lab.options.freeze_sun, "quality must preserve a frozen environment");
    assert!(!settings.always_rain);
    assert_eq!(lab.environment.unwrap().hour, 18.0);
}

#[test]
fn menu_and_f8_share_profile_requests_and_overrides_survive_preview() {
    use crate::frontend::graphics_options::GraphicsSetting;
    use crate::settings::{GraphicsQuality, Partial, VisualStyle};
    let ctx = egui::Context::default();
    let mut lab = GraphicsLab {
        open: true,
        developer: true,
        stats: ExperimentStats { supported: true, ..Default::default() },
        ..Default::default()
    };
    let mut settings = Settings::from(Partial::default());
    let mut changed = Partial::default();
    assert!(GraphicsSetting::Style.step(&mut settings, &mut changed, true));
    assert_eq!(settings.visual_style(), VisualStyle::OriginalPc);
    pass(&ctx, &mut lab, &mut settings, vec![]);
    assert!(lab.options.original_shadows && lab.options.sun_shadows && lab.options.shadow_projection.is_some());
    choose(&ctx, &mut lab, &mut settings, "Visual style", "Enhanced");
    assert_eq!(settings.visual_style(), VisualStyle::Enhanced);
    assert!(settings.appearance.lighting.sun_shadows);
    choose(&ctx, &mut lab, &mut settings, "Graphics preset", "Performance");
    assert_eq!(settings.appearance.quality, GraphicsQuality::Low);
    assert_eq!(settings.visual_style(), VisualStyle::Enhanced);
    click(&ctx, &mut lab, &mut settings, "Shadows");
    click(&ctx, &mut lab, &mut settings, "Sun shadows");
    assert!(!settings.appearance.lighting.sun_shadows);
    assert_eq!(settings.visual_style(), VisualStyle::Custom);
    lab.open = false;
    pass(&ctx, &mut lab, &mut settings, vec![]);
    assert!(!settings.appearance.lighting.sun_shadows, "closed lab must not restore stale options");
    assert_eq!(settings.shadows, crate::settings::ShadowQuality::Off);
}

#[test]
fn restore_uses_canonical_startup_lighting_and_profile_load_only_owns_appearance() {
    let mut settings = Settings::from(crate::settings::Partial::default());
    settings.select_visual_style(crate::settings::VisualStyle::Enhanced);
    let startup = settings;
    let mut lab = GraphicsLab { options: Default::default(), ..Default::default() };
    lab.remember_startup(&settings);
    settings.select_visual_style(crate::settings::VisualStyle::OriginalPc);
    lab.restore_startup(&mut settings);
    assert_eq!(settings.appearance, startup.appearance);
    assert_eq!(settings.shadows, startup.shadows);
    assert_eq!(lab.options, startup.appearance.lighting);
    let mut saved = startup;
    saved.select_visual_style(crate::settings::VisualStyle::OriginalPc);
    settings.tire_smoke = !saved.tire_smoke;
    settings.always_rain = !saved.always_rain;
    presets::restore_appearance(&mut settings, &saved);
    assert_eq!(settings.appearance, saved.appearance);
    assert_eq!(settings.shadows, saved.shadows);
    assert_ne!(settings.tire_smoke, saved.tire_smoke);
    assert_ne!(settings.always_rain, saved.always_rain);
}

#[test]
fn section_resets_and_lighting_presets_keep_material_selection_independent() {
    let ctx = egui::Context::default();
    let mut lab = GraphicsLab {
        open: true,
        developer: true,
        stats: ExperimentStats { supported: true, ..Default::default() },
        ..Default::default()
    };
    let mut s = Settings::from(crate::settings::Partial::default());
    s.select_visual_style(crate::settings::VisualStyle::Enhanced);
    click(&ctx, &mut lab, &mut s, "Lighting comparisons");
    assert!(s.appearance.lighting.original_world_materials);
    choose(&ctx, &mut lab, &mut s, "Layers", "Sun");
    click(&ctx, &mut lab, &mut s, "Lighting");
    assert!(s.appearance.lighting.original_world_materials);
    click(&ctx, &mut lab, &mut s, "Reset page");
    assert!(s.appearance.lighting.original_world_materials);
    click(&ctx, &mut lab, &mut s, "Materials");
    click(&ctx, &mut lab, &mut s, "Reset page");
    assert!(s.appearance.lighting.original_world_materials);
}

/// Take `choice` on a row of the weather page, or press the row when there is none to take.
fn on_weather(ctx: &egui::Context, lab: &mut GraphicsLab, settings: &mut Settings, row: &str, choice: &str) {
    let mut asked = lab.environment_change;
    let mut pass = |events| {
        driver::pass(ctx, events, |ctx| {
            let shell = kit::Shell {
                panel: crate::devtools::panels::Panel::ExtraOptions,
                sections: &[],
                status: String::new(),
                message: None,
                dock: kit::Dock::Left,
            };
            shell.show(ctx, &mut 0, |_| {}, |ui, _| asked = weather_page(ui, lab, settings).or(asked));
        })
    };
    match choice {
        "" => driver::click(&mut pass, row),
        choice => driver::choose(&mut pass, row, choice),
    }
    lab.environment_change = asked;
}

#[test]
fn environment_comparison_presets_are_independent_and_session_local() {
    use crate::viewer::{Environment, SunMode};
    let ctx = egui::Context::default();
    let mut lab = GraphicsLab { open: true, environment: Some(Environment::default()), ..Default::default() };
    let mut settings = Settings::from(crate::settings::Partial::default());
    on_weather(&ctx, &mut lab, &mut settings, "Clouds", "Overcast");
    assert_eq!(lab.environment_change.unwrap().cloud_override, Some(1.0));
    assert!(lab.environment_change.unwrap().settle_clouds, "the sky changes at once");
    assert!(!settings.always_rain, "overcast is a cloud comparison, not a rain storm");
    on_weather(&ctx, &mut lab, &mut settings, "Clouds", "Cloudy");
    assert_eq!(lab.environment_change.unwrap().cloud_override, Some(0.5));
    on_weather(&ctx, &mut lab, &mut settings, "Clouds", "Clear");
    assert_eq!(lab.environment_change.unwrap().cloud_override, Some(0.0));
    on_weather(&ctx, &mut lab, &mut settings, "Clouds", "By weather");
    assert_eq!(lab.environment_change.unwrap().cloud_override, None);
    on_weather(&ctx, &mut lab, &mut settings, "Time of day details", "");
    on_weather(&ctx, &mut lab, &mut settings, "Sun cycle", "Original");
    assert_eq!(lab.environment_change.unwrap().sun_mode, SunMode::OriginalCycle);
    on_weather(&ctx, &mut lab, &mut settings, "Sun cycle", "Fixed");
    assert_eq!(lab.environment_change.unwrap().sun_mode, SunMode::FixedPhase);
}

#[test]
fn car_lighting_panel_groups_features_and_retains_advanced_tuning() {
    let ctx = egui::Context::default();
    let mut settings = Settings::from(crate::settings::Partial::default());
    settings.select_visual_style(crate::settings::VisualStyle::Enhanced);
    settings.appearance.lighting.sky_strength = 0.91;
    let mut lab = GraphicsLab {
        open: true,
        tab: profiles::Tab::Lighting,
        options: settings.appearance.lighting,
        stats: ExperimentStats { supported: true, ..Default::default() },
        ..Default::default()
    };
    pass(&ctx, &mut lab, &mut settings, vec![]);
    let shapes = pass(&ctx, &mut lab, &mut settings, vec![]);
    assert!(driver::texts(&shapes).contains(&"Car lighting"));
    assert!(!driver::texts(&shapes).contains(&"Clearcoat"));
    click(&ctx, &mut lab, &mut settings, "Car lighting details");
    click(&ctx, &mut lab, &mut settings, "Clearcoat");
    assert!(!lab.options.clearcoat);
    choose(&ctx, &mut lab, &mut settings, "Car lighting", "Enhanced");
    assert!(lab.options.clearcoat && lab.options.paint_response && lab.options.car_skylight);
    choose(&ctx, &mut lab, &mut settings, "Car lighting", "Original PC");
    assert_eq!(settings.car_shading, crate::settings::CarShading::Original);
    assert_eq!(lab.options.sky_strength, 0.91);
    assert!(!lab.options.cached_reflections);
}

#[path = "graphics_lab_garage_tests.rs"]
mod garage_transaction;

/// The pages show the new names; the search also finds a setting by the ones it had before.
#[test]
fn the_search_finds_a_setting_by_its_former_names() {
    let ctx = egui::Context::default();
    let mut lab = GraphicsLab {
        open: true,
        stats: ExperimentStats { supported: true, ..Default::default() },
        ..Default::default()
    };
    let mut settings = Settings::from(crate::settings::Partial::default());
    settings.select_visual_style(crate::settings::VisualStyle::Enhanced);
    pass(&ctx, &mut lab, &mut settings, vec![]);
    for (query, name) in [
        ("steady highlights", "Specular anti-aliasing"),
        ("world highlight anti-aliasing", "Specular anti-aliasing"),
        ("specular anti-aliasing", "Specular anti-aliasing"),
        ("dark corners", "Vignette"),
        ("glow", "Bloom"),
        ("colour look", "Visual treatment"),
        ("tyre smoke", "Tire smoke"),
        ("light from around", "Ambient light on cars"),
        ("reuse still", "Cache static shadows"),
    ] {
        kit::search_for(&ctx, query);
        pass(&ctx, &mut lab, &mut settings, vec![]);
        let shapes = pass(&ctx, &mut lab, &mut settings, vec![]);
        assert!(driver::texts(&shapes).contains(&name), "{query}: {:?}", driver::texts(&shapes));
    }
}
