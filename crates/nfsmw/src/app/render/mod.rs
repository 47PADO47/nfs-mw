//! The render bridge: the one place where the app creates the renderer and draws a frame.
//!
//! The app only knows [`RenderBackend`](blackbox_gfx::RenderBackend). Each renderer has a factory in its own
//! file here ([`native`] is the Black Box renderer); swapping the renderer replaces that factory, not the game
//! code (docs/decisions/0001-bevy.md, docs/decisions/0004-swappable-renderers.md).

mod bevy;
mod native;
pub mod select;
mod static_frame;
pub use static_frame::StaticFrames;

use std::time::Instant;

use bevy_app::AppExit;
use bevy_ecs::prelude::*;
use bevy_time::{Real, Time};
use bevy_window::{PrimaryWindow, RawHandleWrapper, Window};
use bevy_winit::DisplayHandleWrapper;
use blackbox_gfx::RenderBackend;

use super::host::{ErrorSlot, Host};
use super::screenshot;
use crate::gui::UiOutput;
use crate::input::{Action, ActionState, MouseCapture};
use crate::settings::{RendererKind, Settings};
pub use bevy::{add_plugin as add_bevy_plugin, create as create_bevy_renderer};

/// Longest step a scene is asked to advance by, so a stall does not throw the camera across the map.
const MAX_STEP: f32 = 0.1;
/// Frames a screenshot run lets the UI and the metrics settle for before capturing.
const SCREENSHOT_SETTLE_FRAMES: u32 = 3;

/// The renderer chosen at startup (the `renderer` setting after the build and probe checks). It cannot change
/// while the app runs: switching renderer needs a restart.
#[derive(Resource, Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActiveRenderer(pub RendererKind);

/// Run condition: the native renderer is the active one.
pub fn using_blackbox(active: Res<ActiveRenderer>) -> bool {
    active.0 == RendererKind::Blackbox
}

/// Run condition: the Bevy renderer is the active one.
pub fn using_bevy(active: Res<ActiveRenderer>) -> bool {
    active.0 == RendererKind::Bevy
}

/// Create the renderer as soon as the window has a native handle.
#[allow(clippy::too_many_arguments)]
pub fn create_renderer(
    mut host: NonSendMut<Host>,
    window: Single<(&RawHandleWrapper, &Window), With<PrimaryWindow>>,
    display: Res<DisplayHandleWrapper>,
    settings: Res<Settings>,
    errors: Res<ErrorSlot>,
    mut capture: ResMut<MouseCapture>,
    mut exit: MessageWriter<AppExit>,
) {
    if host.renderer.is_some() {
        return;
    }
    let (raw, win) = *window;
    let size = (win.physical_width(), win.physical_height());
    match start(&mut host, raw, size, &display, &settings) {
        Ok(()) => capture.0 = host.scene.captures_mouse() && host.screenshot.is_none(),
        Err(e) => {
            errors.set(e);
            exit.write(AppExit::error());
        }
    }
}

fn start(
    host: &mut Host,
    raw: &RawHandleWrapper,
    size: (u32, u32),
    display: &DisplayHandleWrapper,
    settings: &Settings,
) -> anyhow::Result<()> {
    let renderer = {
        let _trace = blackbox_trace::scope("Start: create the renderer");
        native::create(raw, size, display, settings)?
    };
    finish(host, renderer, size, settings)
}

/// What every renderer gets once it exists: the graphics settings, then the scene's resources.
fn finish(
    host: &mut Host,
    mut renderer: Box<dyn RenderBackend>,
    size: (u32, u32),
    settings: &Settings,
) -> anyhow::Result<()> {
    let info = renderer.info();
    log::info!("renderer: {} on {} (requested backend: {})", info.renderer, info.summary(), settings.backend);
    host.graphics.apply(renderer.as_mut(), settings, host.scene.world_camera_optics());
    {
        let _trace = blackbox_trace::scope("Start: first scene");
        host.scene.init(renderer.as_mut())?;
    }
    host.scene.set_transmission(host.transmission);
    host.scene.set_traffic(host.traffic);
    host.scene.set_camera_mode(host.camera_mode);
    host.scene.set_wheel_options(host.wheel);
    // Pipelines are otherwise built inside the first frame that draws with them, which stalls that frame. The
    // scene's materials exist now, so build what they need before the first frame; a scene loaded later
    // calls `prewarm` again once its own materials exist.
    renderer.prewarm();
    host.size = size;
    host.renderer = Some(renderer);
    Ok(())
}

/// Follow the window's size.
pub fn resize(mut host: NonSendMut<Host>, window: Single<&Window, With<PrimaryWindow>>) {
    let size = (window.physical_width(), window.physical_height());
    let host = &mut *host;
    if size != host.size
        && let Some(r) = host.renderer.as_mut()
    {
        r.resize([size.0, size.1]);
        host.size = size;
    }
}

pub fn update_scene(
    mut host: NonSendMut<Host>,
    actions: Res<ActionState>,
    split: Res<crate::input::SplitInput>,
    time: Res<Time>,
    real: Res<Time<Real>>,
    mut settings: ResMut<Settings>,
    garage: Res<crate::garage::Overlay>,
) {
    let _span = bevy_log::info_span!("render::scene_update").entered();
    let _trace = blackbox_trace::scope("Scene: update");
    let host = &mut *host;
    let Some(renderer) = host.renderer.as_mut() else { return };
    // The camera hotkey changes the setting in memory (not the config file); the scene follows it below.
    if actions.just_pressed(Action::CycleCamera) && host.scene.takes_camera_setting() {
        settings.camera_mode = host.scene.next_camera_mode(settings.camera_mode);
        if let crate::settings::CameraMode::Extra(key) = settings.camera_mode {
            let name = crate::modding::camera_views::name_of(key).unwrap_or_default();
            crate::hud::set_mod_message(&name, crate::hud::ModMessageTone::Info, 2.0);
        }
    }
    host.transmission = settings.transmission;
    host.camera_mode = settings.camera_mode;
    host.scene.set_transmission(settings.transmission);
    host.traffic = crate::settings::TrafficSettings::from(&*settings);
    host.scene.set_traffic(host.traffic);
    host.scene.set_camera_mode(settings.camera_mode);
    host.scene.set_detail(settings.detail);
    crate::scenes::world::car_damage::set(settings.player_rows.car_damage);
    host.scene.set_road_reflections(settings.road_reflections, settings.road_reflection_resolution);
    host.rear_view_mirror = settings.rear_view_mirror;
    host.wheel = settings.wheel_options();
    host.scene.set_wheel_options(host.wheel);
    // Startup console settings have run in Commands before a screenshot's scripted simulation.
    if host.screenshot.is_some() && host.frames == 0 {
        screenshot::wait_ready(host.scene.as_mut(), renderer.as_mut());
    }
    host.scene.set_garage_open(garage.open || garage.menu);
    host.scene.set_second_input(&split.second);
    let step = time.delta_secs().min(MAX_STEP);
    // Only a frame that met the limit stalled: a scripted clock runs at its own pace.
    crate::scenes::world::moment_cams_world::set_stall(match step < MAX_STEP {
        true => 0.0,
        false => (real.delta_secs() - step).max(0.0),
    });
    host.scene.update(renderer.as_mut(), &actions, step);
}

/// Draw the scene and the UI over it, or (screenshot runs) capture it once the UI has settled.
pub fn draw(
    mut host: NonSendMut<Host>,
    mut ui: ResMut<UiOutput>,
    errors: Res<ErrorSlot>,
    mut exit: MessageWriter<AppExit>,
    window: Single<&Window, With<PrimaryWindow>>,
    time: Res<Time>,
    (settings, mut ui_was_hidden): (Res<Settings>, Local<bool>),
) {
    let _span = bevy_log::info_span!("render::draw").entered();
    let _trace = blackbox_trace::scope("Render bridge: draw");
    let host = &mut *host;
    let Some(renderer) = host.renderer.as_mut() else { return };
    renderer.end_latency_simulation();
    // A menu over a backdrop or a frozen world holds still: once its picture has settled the renderer shows the kept
    // scene image and draws only the UI, and the scene's own per-frame renderer work (captures, the rear view) waits.
    // Screenshot and benchmark runs draw every frame.
    let split_on = host.scene.split_active();
    let still = host.screenshot.is_none() && host.bench.is_none() && !split_on && host.scene.menu_frame();
    let settled = still && host.static_frames.settled(&**renderer);
    for patch in ui.patches.drain(..) {
        renderer.update_ui_texture(&patch.as_patch());
    }
    if let Some(layer) = ui.layer.take() {
        host.mirror.set_layer(renderer.as_mut(), layer);
    }
    for id in ui.freed.drain(..) {
        renderer.free_ui_texture(id);
    }
    let ui_hidden = host.scene.screenshot_ui_hidden();
    if *ui_was_hidden
        && !ui_hidden
        && let Some(base) = host.mirror.base_layer()
    {
        renderer.set_ui_layer_ref(base);
    }
    *ui_was_hidden = ui_hidden;
    if host.rear_view_mirror && !settled {
        host.mirror.update(renderer.as_mut(), host.scene.as_mut());
    }
    // The streaks go over the last HUD layer, every frame, so they stay while the presenter is quiet.
    let size = [window.width(), window.height()];
    let strength = if split_on { 0.0 } else { host.scene.speed_streaks() };
    // Their clock stops with the game, so a paused frame shows them still rather than racing past the menu.
    let clock = host.streaks.advance(time.delta_secs(), host.scene.paused());
    host.streaks.show(renderer.as_mut(), host.mirror.base_layer(), strength, size, clock);
    // A split-screen race draws the two halves as pictures under the HUD; the main frame has nothing of its own.
    match split_on {
        true => host.split.update(renderer.as_mut(), host.scene.as_mut(), host.mirror.base_layer(), size),
        false => host.split.stop(renderer.as_mut(), host.mirror.base_layer()),
    }

    if ui_hidden {
        renderer.set_ui_layer(ui.kept.clone().unwrap_or_default());
    }
    let aspect = renderer.aspect_ratio();
    if !settled {
        host.scene.prepare_frame(renderer.as_mut(), aspect);
    }
    let note = match host.picture.is_some() || host.screenshot.is_some() {
        true => crate::devtools::shot_line(host.scene.as_mut()),
        false => String::new(),
    };
    let blank = super::split::blank_frame();
    let (params, instances) = match split_on {
        true => (blank, &[][..]),
        false => host.scene.frame(renderer.aspect_ratio()),
    };
    let result = if let Some(plan) = host.screenshot.as_mut() {
        host.frames += 1;
        let unsettled = host.frames < SCREENSHOT_SETTLE_FRAMES || host.hold_capture || host.ui_loading;
        if host.pending_capture.is_none() && unsettled {
            return;
        }
        // A picture a script asks for goes before those of the run itself.
        if host.pending_capture.is_none() && host.picture.is_some() {
            screenshot::service(&mut host.picture, renderer.as_mut(), &params, instances, host.size, &note);
            return;
        }
        let started = match host.pending_capture.take() {
            Some(pending) => Ok(pending),
            None => match plan.due(Instant::now()) {
                None => return,
                Some(path) => {
                    let last = plan.finished();
                    screenshot::request(renderer.as_mut(), &params, instances, host.size).map(|id| (id, path, last))
                }
            },
        };
        // A renderer that works on the capture for a few frames is asked again every frame until it is done.
        let written = started.and_then(|(id, path, last)| {
            if screenshot::poll(renderer.as_mut(), id, &path, &note)? {
                return Ok(Some(last));
            }
            host.pending_capture = Some((id, path, last));
            Ok(None)
        });
        written.map(|done| {
            let Some(last) = done else { return };
            if let Some(status) = host.scene.status() {
                println!("{status}");
            }
            if last {
                exit.write(AppExit::Success);
            }
        })
    } else {
        let _span = bevy_log::info_span!("render::submit").entered();
        let _trace = blackbox_trace::scope("Render bridge: submit");
        host.cpu_update_ms = host.cpu_work_started.elapsed().as_secs_f32() * 1000.0;
        let reuse = host.static_frames.next(&**renderer, (still, host.scene_changes), &settings, &params, instances);
        renderer.set_scene_reuse(reuse);
        host.screenshots.submit(renderer.as_mut());
        let rendered: anyhow::Result<()> =
            renderer.render(&params, instances).map(|_| host.frames += 1).map_err(Into::into);
        screenshot::service(&mut host.picture, renderer.as_mut(), &params, instances, host.size, &note);
        rendered.and_then(|()| service_nis_capture(renderer.as_mut(), &params, instances))
    };
    if let Err(e) = result {
        errors.set(e);
        exit.write(AppExit::error());
    }
}

/// The NIS frame capture (`parity/nis_capture.rs`): starts the frame the world asked for, off-screen with the same
/// scene, and writes the one being drawn once it is ready. A frame that fails is logged and the scene goes on.
fn service_nis_capture(
    renderer: &mut dyn RenderBackend,
    params: &blackbox_gfx::FrameParams,
    instances: &[blackbox_gfx::Instance],
) -> anyhow::Result<()> {
    use crate::parity::nis_capture;
    if !nis_capture::enabled() {
        return Ok(());
    }
    if let Some((path, size)) = nis_capture::take_request() {
        match screenshot::request(renderer, params, instances, (size[0], size[1])) {
            Ok(id) => nis_capture::started(id, path),
            Err(e) => log::warn!("NIS capture: {} not started: {e}", path.display()),
        }
    }
    let Some((id, path)) = nis_capture::in_flight() else { return Ok(()) };
    match screenshot::poll(renderer, id, &path, "") {
        Ok(false) => {}
        Ok(true) => nis_capture::finished(),
        Err(e) => {
            log::warn!("NIS capture: {} not written: {e}", path.display());
            nis_capture::finished();
        }
    }
    Ok(())
}
