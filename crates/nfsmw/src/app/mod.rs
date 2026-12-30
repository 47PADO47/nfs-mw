//! The application: a Bevy `App` that owns the window, the loop, the input and the schedule, and
//! hands each frame to a renderer behind the `blackbox-gfx` `RenderBackend` trait (see
//! `docs/decisions/0001-bevy.md`).
//!
//! The seam to the renderer is [`render`]: it is the only place that creates the renderer or draws, and
//! `render/native.rs` is the only file that names the native `blackbox-render` crate.

mod bench;
mod cursor;
pub(crate) mod graphics;
mod host;
mod icon;
mod latency;
pub(crate) mod mirror;
// The world host of a multiplayer server (`scenes::world::net`) draws with it: the listen server's thread and
// `--dedicated` (`crate::net`). Its resource tracking is for the tests, and without the `multiplayer` feature only the
// tests reach it at all.
#[allow(dead_code)]
pub(crate) mod null_backend;
pub mod pacing;
pub(crate) mod render;
mod screenshot;
mod screenshots;
mod split;
pub mod start_screen;
mod streaks;
#[cfg(test)]
pub(crate) use null_backend as test_backend;
pub use screenshot::Picture;
#[cfg(test)]
pub use screenshot::{Plan, save as save_picture};
pub mod window;

pub use cursor::update as cursor_update;
pub use host::Host;
pub use render::select::BEVY_COMPILED;

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use anyhow::{Result, anyhow};
use bevy_a11y::AccessibilityPlugin;
use bevy_app::{App, AppExit, First, Last, PreUpdate, TaskPoolPlugin, TerminalCtrlCHandlerPlugin, Update};
use bevy_asset::AssetPlugin;
use bevy_ecs::schedule::{IntoScheduleConfigs, SingleThreadedExecutor, SystemSet};
use bevy_gilrs::GilrsPlugin;
use bevy_image::ImagePlugin;
use bevy_input::InputPlugin;
use bevy_time::TimePlugin;
use bevy_window::{Window, WindowPlugin, WindowResolution};
use bevy_winit::{WinitPlugin, WinitSettings};

use crate::devtools::DevToolsPlugin;
use crate::gui::GuiPlugin;
use crate::input::{Bindings, InputLayerPlugin};
use crate::settings::Settings;
use crate::viewer::Scene;
use host::ErrorSlot;

/// The order of a frame's work in `Update`.
#[derive(SystemSet, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FrameSet {
    /// Create the renderer, handle the cursor, follow the window size.
    Prepare,
    /// Apply console commands and live settings before scene simulation.
    Commands,
    /// Mods see the frame start: the frame event, then the mods' own commands and timers.
    ModsPre,
    /// The front end: menus, pause, switching scenes.
    Frontend,
    SceneUpdate,
    /// Mods see the scene's update: the tick event and the events the scene queued.
    ModsPost,
    /// Build the UI (overlay, console).
    Ui,
    /// The HUD goes under the UI layer.
    Hud,
    /// Hand the frame to the renderer.
    Draw,
}

/// What to do besides showing the scene.
#[derive(Default)]
pub struct RunOptions {
    /// Write a PNG and exit instead of opening an interactive window.
    pub screenshot: Option<PathBuf>,
    /// Physical off-screen target size; `None` preserves the default screenshot dimensions.
    pub screenshot_size: Option<[u32; 2]>,
    /// Seconds to wait after the scene is ready before the first capture.
    pub screenshot_delay: f32,
    /// How many captures to take (numbered files when more than one).
    pub screenshot_count: u32,
    /// Seconds between captures.
    pub screenshot_interval: f32,
    /// Console commands to run once the renderer is up (`--exec`).
    pub exec: Vec<String>,
    /// Start with the console open.
    pub open_console: bool,
    /// Start with the runtime garage open when the scene supports it.
    pub open_garage: bool,
    pub garage_tab: Option<crate::garage::OptionsTab>,
    /// Show the in-game HUD, reading its data from this install.
    pub hud: Option<game_install::GameDir>,
    /// Numbers the HUD shows until the scene supplies its own (`--hud-demo`).
    pub hud_demo: Option<crate::hud::HudState>,
    /// A development fixture the HUD shows in place of the scene's state, with the settings it needs (`--hud-scenario`,
    /// `devtools/hud_scenarios`). `None` on every other run.
    pub hud_scenario: Option<crate::devtools::hud_scenarios::HudScenario>,
    /// Open the sound device and play the scene's sound, reading banks from this install.
    pub audio: Option<game_install::GameDir>,
    /// Run the front end (menus, game flow) on top of the scene.
    pub frontend: Option<crate::frontend::FrontendPlugin>,
    /// Measure frame times for this many seconds once the scene is loaded, print them and exit (`--bench-seconds`).
    pub bench_seconds: Option<f32>,
    /// Keep the window hidden, unfocused and off-screen (`--offscreen`), as a screenshot run does.
    pub offscreen: bool,
    /// The mods the install was opened with (see [`crate::modding::open_install`]); `None` runs without them.
    pub mods: Option<crate::modding::Mods>,
    /// The LAN session the game starts with; an idle one without an install when `None`.
    #[cfg(feature = "multiplayer")]
    pub net: Option<crate::net::NetPlugin>,
}

impl RunOptions {
    /// Run with the mods `mods` loaded (they were started before the install was opened).
    pub fn with_mods(mut self, mods: crate::modding::Mods) -> Self {
        self.mods = Some(mods);
        self
    }
}

/// The size a `--bench-seconds` run draws at when `--screenshot-size` does not say.
const BENCH_SIZE: [u32; 2] = [1920, 1080];

/// Open a window and run `scene` until the user quits (or write the screenshot and exit).
pub fn run(scene: Box<dyn Scene>, settings: &Settings, options: RunOptions) -> Result<()> {
    let RunOptions {
        screenshot,
        screenshot_size,
        screenshot_delay,
        screenshot_count,
        screenshot_interval,
        exec,
        open_console,
        open_garage,
        garage_tab,
        hud,
        hud_demo,
        hud_scenario,
        audio,
        frontend,
        bench_seconds,
        offscreen,
        mods,
        #[cfg(feature = "multiplayer")]
        net,
    } = options;
    // A `--hud-scenario` run starts with the settings its fixture needs (the HUD on, the scenario's map mode).
    let scenario_settings = hud_scenario.map(|scenario| scenario.settings(*settings));
    let settings = scenario_settings.as_ref().unwrap_or(settings);
    let plan = screenshot
        .clone()
        .map(|path| screenshot::Plan::new(path, screenshot_delay, screenshot_count, screenshot_interval));
    let error = ErrorSlot(Arc::new(Mutex::new(None)));
    let mut window = Window { title: crate::i18n::t!("menus-game-title"), ..Window::default() };
    // Screenshots, `--offscreen` and benchmarks run in a hidden window off the desktop: they never take the focus, and
    // a benchmark measures a fixed size (`--screenshot-size`, else 1920x1080) instead of whatever the monitor is.
    let hidden = screenshot.is_some() || offscreen || bench_seconds.is_some();
    crate::out_of_memory::show_window(!hidden);
    if hidden {
        let default = match screenshot.is_none() && bench_seconds.is_some() {
            true => BENCH_SIZE,
            false => [screenshot::SIZE.0, screenshot::SIZE.1],
        };
        let [w, h] = screenshot_size.unwrap_or(default);
        window.visible = false;
        window.focused = false;
        window.position = bevy_window::WindowPosition::At([-32768, -32768].into());
        window.resolution = WindowResolution::new(w, h).with_scale_factor_override(1.0);
    }
    start_screen::hide_behind(&mut window);

    // The renderer is fixed here, before the App exists: a bevy request this build or PC cannot satisfy falls back
    // to the native renderer, because Bevy panics when it finds no adapter once the app is built.
    let renderer = render::select::choose(settings.renderer, settings.backend);
    let mut app = App::new();
    app.add_plugins((
        TaskPoolPlugin::default(),
        TimePlugin,
        InputPlugin,
        AccessibilityPlugin,
        // Before the window: the cursor plugin in `bevy_winit` needs the asset server and the image assets.
        AssetPlugin::default(),
        ImagePlugin::default(),
        WindowPlugin { primary_window: Some(window), ..WindowPlugin::default() },
        WinitPlugin::default(),
        GilrsPlugin,
        InputLayerPlugin,
        GuiPlugin,
        DevToolsPlugin,
    ))
    .insert_resource(*settings)
    .insert_resource(render::ActiveRenderer(renderer))
    .insert_resource(window::WindowModes::new(hidden))
    .insert_resource(frame_step())
    .insert_resource(Bindings::load(settings))
    .insert_resource(error.clone())
    // The theme registry (`ui/theme`). The HUD and menu presenters resolve their slots through it (`ui/theme/compose.rs`).
    .insert_resource(crate::ui::theme::UiThemes::build())
    .insert_non_send(Host::new(scene, settings, plan).with_bench(bench_seconds))
    .configure_sets(
        Update,
        (
            FrameSet::Prepare,
            FrameSet::Commands,
            FrameSet::ModsPre,
            FrameSet::Frontend,
            FrameSet::SceneUpdate,
            FrameSet::ModsPost,
            FrameSet::Ui,
            FrameSet::Hud,
            FrameSet::Draw,
        )
            .chain(),
    )
    .add_systems(
        Update,
        (
            window::set_icon,
            window::shortcut,
            screenshots::prepare,
            window::update,
            render::create_renderer.run_if(render::using_blackbox),
            render::create_bevy_renderer.run_if(render::using_bevy),
            cursor::update,
            render::resize,
        )
            .chain()
            .in_set(FrameSet::Prepare),
    )
    .add_systems(Update, render::update_scene.in_set(FrameSet::SceneUpdate))
    .add_systems(Update, graphics::apply.in_set(FrameSet::Draw).before(render::draw))
    .add_systems(Update, crate::settings::hd_content::publish.in_set(FrameSet::Prepare))
    .add_systems(Update, crate::settings::custom_fonts::publish.in_set(FrameSet::Prepare))
    .add_systems(Update, crate::settings::fe_shadows::publish.in_set(FrameSet::Prepare))
    .add_systems(Update, crate::ui::theme::sync_active_theme.in_set(FrameSet::Prepare))
    .add_systems(Update, crate::ui::theme::sync_mod_themes.in_set(FrameSet::Prepare))
    .add_systems(Update, render::draw.in_set(FrameSet::Draw))
    .add_systems(bevy_app::First, latency::begin.before(bevy_time::TimeSystems).after(crate::devtools::trace::begin))
    .add_systems(bevy_app::PreUpdate, latency::input.after(bevy_input::InputSystems))
    // Before `Last`, where the change reaches the window: one update later there is none, because the loop then waits
    // for the redraw of a window that is still hidden.
    .add_systems(bevy_app::PostUpdate, start_screen::hand_over)
    .add_systems(Last, (start_screen::hide_ended, pacing::end_of_frame));
    if bench_seconds.is_some() {
        // An unfocused window would otherwise be updated at 60 Hz, and the numbers would be the cap's.
        app.insert_resource(WinitSettings::continuous());
    }
    if renderer == crate::settings::RendererKind::Bevy {
        render::add_bevy_plugin(&mut app, settings.backend);
    }
    if let Some(dir) = hud {
        let career = frontend.as_ref().map(|plugin| plugin.career.clone()).unwrap_or_default();
        app.add_plugins(crate::hud::HudPlugin { dir, initial: hud_demo.unwrap_or_default(), career });
    }
    if let Some(scenario) = hud_scenario {
        app.insert_resource(crate::devtools::hud_scenarios::ActiveScenario(scenario));
    }
    if let Some(dir) = audio {
        app.add_plugins(crate::audio::AudioPlugin { dir });
    }
    app.add_plugins(crate::discord::DiscordPlugin);
    app.add_plugins(crate::movie::FullscreenPlugin);
    app.add_plugins(crate::modding::ModsPlugin);
    if let Some(mods) = mods {
        app.insert_non_send(mods);
    }
    if let Some(plugin) = frontend {
        app.add_plugins(plugin);
    }
    #[cfg(feature = "multiplayer")]
    app.add_plugins(net.unwrap_or_else(|| crate::net::NetPlugin {
        dir: None,
        player: crate::net::PlayerSetup { name: "Player".into(), car: crate::scenes::world::DEFAULT_CAR.into() },
        start: crate::net::NetStart::Idle,
        identity_file: None,
    }));
    // Ctrl+C in the terminal ends the game through the app's own exit, not by killing the process, so the run
    // unwinds and the window closes cleanly (Windows would otherwise report STATUS_CONTROL_C_EXIT).
    app.add_plugins(TerminalCtrlCHandlerPlugin);
    crate::devtools::start_console(&mut app, exec, open_console);
    if open_garage && !open_console {
        crate::garage::start(&mut app, garage_tab);
    }

    single_threaded_frame(&mut app);
    finish(app.run(), error.take())
}

/// Runs the frame's own schedules on the thread that owns the world. Nearly all of their systems take the `Host` as
/// `NonSend`, which pins them to that thread, so the multi-threaded executor can only add its bookkeeping and a hop to
/// the task pool per system. The pool stays free for the AI step (`scenes/world/ai/parallel.rs`) and the renderer.
fn single_threaded_frame(app: &mut App) {
    app.edit_schedule(First, |schedule| {
        schedule.set_executor(SingleThreadedExecutor::new());
    })
    .edit_schedule(PreUpdate, |schedule| {
        schedule.set_executor(SingleThreadedExecutor::new());
    })
    .edit_schedule(Update, |schedule| {
        schedule.set_executor(SingleThreadedExecutor::new());
    })
    .edit_schedule(Last, |schedule| {
        schedule.set_executor(SingleThreadedExecutor::new());
    });
}

/// The exit code the Ctrl+C plugin ends the app with: the player asked to stop, so it is not a failure.
const INTERRUPTED: u8 = 130;

/// Turns the app's exit into the run's result. A reported error wins; a Ctrl+C is a clean stop.
fn finish(exit: AppExit, error: Option<anyhow::Error>) -> Result<()> {
    match exit {
        AppExit::Success => error.map_or(Ok(()), Err),
        AppExit::Error(code) if code.get() == INTERRUPTED => error.map_or(Ok(()), Err),
        AppExit::Error(code) => Err(error.unwrap_or_else(|| anyhow!("the app exited with code {code}"))),
    }
}

/// `NFSMW_LAB_FRAME_SECONDS` gives every frame the same length, however long it takes to draw. A recording that writes each
/// frame then plays back at an even speed.
fn frame_step() -> bevy_time::TimeUpdateStrategy {
    let seconds = std::env::var("NFSMW_LAB_FRAME_SECONDS").ok().and_then(|text| text.parse::<f32>().ok());
    match seconds.filter(|seconds| (0.001..=0.1).contains(seconds)) {
        Some(seconds) => bevy_time::TimeUpdateStrategy::ManualDuration(std::time::Duration::from_secs_f32(seconds)),
        None => bevy_time::TimeUpdateStrategy::Automatic,
    }
}

#[cfg(test)]
mod schedule_tests {
    use super::*;
    use bevy_ecs::system::NonSendMut;

    #[test]
    fn the_frame_schedules_still_run_every_system_in_order_on_one_thread() {
        let mut app = App::new();
        app.insert_non_send(Vec::<u8>::new());
        app.add_systems(First, |mut seen: NonSendMut<Vec<u8>>| seen.push(1));
        app.add_systems(PreUpdate, |mut seen: NonSendMut<Vec<u8>>| seen.push(2));
        app.add_systems(Update, |mut seen: NonSendMut<Vec<u8>>| seen.push(3));
        app.add_systems(Last, |mut seen: NonSendMut<Vec<u8>>| seen.push(4));
        single_threaded_frame(&mut app);
        app.update();
        assert_eq!(app.world().non_send::<Vec<u8>>().as_slice(), &[1, 2, 3, 4]);
    }
}

#[cfg(test)]
mod finish_tests {
    use super::*;
    use std::num::NonZero;

    #[test]
    fn a_ctrl_c_stop_is_a_clean_exit() {
        let code = NonZero::new(INTERRUPTED).unwrap();
        assert!(finish(AppExit::Error(code), None).is_ok());
    }

    #[test]
    fn a_reported_error_still_fails_after_a_ctrl_c() {
        let code = NonZero::new(INTERRUPTED).unwrap();
        assert!(finish(AppExit::Error(code), Some(anyhow!("save failed"))).is_err());
    }

    #[test]
    fn any_other_exit_code_is_a_failure() {
        let code = NonZero::new(1).unwrap();
        assert!(finish(AppExit::Error(code), None).is_err());
    }
}
