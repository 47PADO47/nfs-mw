//! Developer tools: the panels (F5, F6, F7, F8, F11 and F12, F3 for the mods; L3+R3 for the first page), drawn with one set of widgets (`kit`), and the
//! overlays over the game (`overlay.rs`). `docs/devtools.md` says how they fit together.

pub(crate) mod car_list;
mod console;
mod extra_options;
mod graphics_lab;
pub(crate) mod hud_scenarios;
pub(crate) mod kit;
mod logbuf;
mod logfile;
mod menu;
mod metrics;
mod mods_panel;
mod notices;
mod overlay;
pub(crate) mod pad_nav;
pub(crate) mod panels;
pub(crate) mod picture;
mod prefs;
mod readout;
mod shot;
mod show;
mod theme_style;
pub(crate) mod trace;
mod ui_gate;
mod vehicle;
mod world_panel;

pub(crate) use trace::start_with_process as trace_from_start;

use bevy_app::{App, Last, Plugin, Update};
use bevy_ecs::prelude::*;
use bevy_time::{Real, Time};
use bevy_window::{PrimaryWindow, Window};

use crate::gui::{Gui, GuiInput, UiOutput};
use crate::settings::{Settings, UiStyle};
pub(crate) use graphics_lab::GraphicsLab;
pub use logbuf::install as install_logging;
use metrics::Metrics;
pub use metrics::ShowMetrics;
pub use readout::ShowReadout;

pub use console::{Console, start as start_console};

/// How much of the screen's height the pursuit bar takes at the top, in the middle, where an overlay beside a panel would stand.
const PURSUIT_BAR: f32 = 0.14;

/// This view as the line `shot` takes back.
pub(crate) fn shot_line(scene: &mut dyn crate::viewer::Scene) -> String {
    shot::Shot::of(scene).line()
}

pub struct DevToolsPlugin;

impl Plugin for DevToolsPlugin {
    fn build(&self, app: &mut App) {
        console::build(app);
        extra_options::build(app);
        graphics_lab::build(app);
        panels::build(app);
        trace::build(app);
        app.init_resource::<Metrics>()
            .init_resource::<crate::garage::Overlay>()
            .add_systems(Update, run_ui.in_set(crate::app::FrameSet::Ui))
            .add_systems(Last, metrics::collect.before(crate::app::pacing::end_of_frame));
    }
}

/// The LAN menu's state, when the front end has one.
type LanParams<'w> =
    (Option<ResMut<'w, crate::frontend::lan::LanUi>>, Option<NonSendMut<'w, crate::frontend::lan::LanBackend>>);

/// Run the UI pass: feed egui this frame's input, draw the panels, publish the output.
#[allow(clippy::too_many_arguments)]
#[allow(clippy::type_complexity)] // Bevy takes at most 16 system parameters, so the last ones are one tuple
fn run_ui(
    gui: Res<Gui>,
    themes: Res<crate::ui::theme::UiThemes>,
    mut input: ResMut<GuiInput>,
    mut out: ResMut<UiOutput>,
    window: Single<&Window, With<PrimaryWindow>>,
    time: Res<Time<Real>>,
    mut settings: ResMut<Settings>,
    (mut lab, mut extra): (ResMut<graphics_lab::GraphicsLab>, ResMut<extra_options::Overlay>),
    metrics: Res<Metrics>,
    mut console: ResMut<Console>,
    mut host: NonSendMut<crate::app::Host>,
    garage: Res<crate::garage::Overlay>,
    mut capture: ResMut<crate::input::MouseCapture>,
    mut focus: ResMut<crate::input::UiFocus>,
    platform: NonSend<crate::gui::Platform>,
    // Bevy takes at most 16 system parameters: the pass's own memory and the LAN menu's state are one tuple.
    (mut styled_for, mut settled, mut skipped, mut lan, scenario, mut dev, mods): (
        Local<Option<blackbox_ui::Skin>>,
        Local<ui_gate::Settled>,
        Local<bool>,
        LanParams<'_>,
        Option<Res<hud_scenarios::ActiveScenario>>,
        ResMut<panels::DevPanels>,
        Option<NonSend<crate::modding::Mods>>,
    ),
) {
    let _trace = blackbox_trace::scope("UI: build panels");
    let dev = &mut *dev;
    dev.follow_prefs(&gui.ctx, window.height());
    lab.developer |= dev.prefs.graphics_developer;
    let clean = host.picture.as_mut().is_some_and(crate::app::Picture::frame);
    dev.keep_focus(&gui.ctx, clean);
    // A frame with nothing egui-drawn up skips the whole pass (run, tessellation, conversion, output). The pass that
    // follows the last panel clears the renderer's layer; after it nothing is handed over until a panel is up again.
    let now = time.elapsed_secs_f64();
    extra.follow_testing(host.scene.extra_options().is_some_and(|state| state.testing.active()), now);
    extra.follow_toast(host.scene.extra_options(), now);
    let mut notices = notices::all(trace::notice(&lab.recorder), &extra, now);
    if let Some(text) = host.screenshots.notice() {
        notices.push(notices::Notice { text: text.into(), tone: notices::Tone::Plain, strength: 1.0 });
    }
    let visible = ui_gate::Visible {
        scene: host.scene.wants_ui(),
        console: console.open,
        garage: garage.open,
        graphics_lab: lab.open || extra.open,
        metrics: settings.show_metrics != ShowMetrics::Off || dev.prefs.shot,
        readout: !metrics.hud.is_empty(),
        notices: !notices.is_empty(),
        platform_feedback: platform.visible(),
        scenario: scenario.is_some(),
        devtools: dev.any(),
    };
    if !ui_gate::egui_needed(visible, *settled) {
        themes.custom().set_readout(0.0);
        // No panel could take the events: drop them rather than let them pile up.
        input.events.clear();
        dev.events.clear();
        *skipped = true;
        out.kept = None;
        // What the lab's `show` does to the lighting options whether it is open or not.
        if let Some(clean) = graphics_lab::out_of_range_lighting(&settings) {
            settings.appearance.lighting = clean;
        }
        return;
    }
    let (width, height) = (window.width(), window.height());
    let mut events = vec![egui::Event::ModifiersChanged(input.modifiers)];
    // After skipped frames egui has not seen the pointer move: tell it where it is, so a panel that opens under it
    // hovers at once.
    if std::mem::take(&mut *skipped) {
        events.extend(input.pointer.map(egui::Event::PointerMoved));
    }
    events.append(&mut input.events);
    // The controller's moves, as the keys egui reads (`pad_nav`).
    events.append(&mut dev.events);
    let raw = egui::RawInput {
        screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(width, height))),
        time: Some(time.elapsed_secs_f64()),
        predicted_dt: time.delta_secs(),
        events,
        // A press from the console (`devtools press`) stands in for a controller in a run whose window is hidden: egui shows no
        // keyboard focus and reads no key in a window that is not focused.
        focused: window.focused || dev.simulated,
        ..Default::default()
    };
    // The panels draw in the active theme's palette, radius, padding and text size, as the game does. The style is
    // built and set only when the skin it comes from changes, not every frame.
    if styled_for.as_ref() != Some(themes.skin()) {
        gui.ctx.set_global_style(theme_style::style_from(themes.skin()));
        *styled_for = Some(themes.skin().clone());
    }
    let (lan_ui, lan_backend) = (&mut lan.0, &mut lan.1);
    let scene_hidden = host.scene.screenshot_ui_hidden();
    let shot_alone = scene_hidden && dev.prefs.shot && dev.prefs.shot_when_hidden;
    let wants_shot = dev.prefs.shot || dev.menu || extra.open;
    let shot = match wants_shot {
        true => shot::Shot::of(host.scene.as_mut()),
        false => shot::Shot::default(),
    };
    gui.frame(raw, window.scale_factor(), dev.zoom, &mut out, |ctx| {
        let shown_shot = dev.prefs.shot.then(|| shot.clone().only(dev.prefs.shot_fields));
        if let Some(shot) = shown_shot.as_ref().filter(|_| shot_alone) {
            overlay::shot_only(ctx, &dev.prefs, shot);
            return;
        }
        kit::begin_pass(ctx, dev.pad);
        // The scene's panels first: the overlays sit beside them, so they know how far in to go.
        let left = host.scene.ui(ctx);
        if !clean {
            console::show(ctx, &mut console);
            graphics_lab::show_world(ctx, &mut lab, &mut settings, &metrics, host.scene.as_mut());
            let mut panels = show::Panels {
                ctx,
                dev: &mut *dev,
                host: &mut host,
                settings: &mut settings,
                lab: &mut lab,
                metrics: &metrics,
                shot: &shot,
                scenario: scenario.as_deref(),
                mods: mods.as_deref(),
            };
            panels.go_to();
            match (panels.dev.menu, panels.dev.vehicle || panels.dev.mods, extra.open, garage.open) {
                (true, ..) => panels.home(),
                (_, true, ..) if panels.dev.mods => panels.mods(),
                (_, true, ..) => panels.vehicle(),
                (_, _, true, _) => panels.world(),
                (.., true) => panels.cars(),
                _ => {}
            }
            if let Some(request) = kit::take_request(ctx) {
                dev.request(request);
            }
        }
        let net = lan_ui.as_deref_mut().and_then(|ui| crate::frontend::lan::stats_line(ui, lan_backend.as_deref_mut()));
        let net = overlay::net_line_shown(settings.show_metrics, settings.net.show_stats, net);
        let view = overlay::View {
            level: settings.show_metrics,
            metrics: &metrics,
            prefs: &dev.prefs,
            shot: shown_shot.as_ref(),
            net: net.as_deref(),
            left: kit::inset(ctx).max(left),
            top: match kit::inset(ctx) > 0.0 {
                true => ctx.content_rect().height() * PURSUIT_BAR,
                false => 0.0,
            },
            // The shot line says where the car is as well.
            readout: match shown_shot.is_some() && settings.show_readout == ShowReadout::Minimal {
                true => "",
                false => &metrics.hud,
            },
            notices: &notices,
            beside_hud: settings.ui_style != UiStyle::Custom && host.scene.extra_options().is_some(),
        };
        // The Custom HUD's top left column starts under what stands there.
        let reach = overlay::show(ctx, &view);
        themes.custom().set_readout(reach / ctx.content_rect().height().max(1.0));
        platform.show(ctx);
        if let Some(scenario) = scenario.as_deref() {
            hud_scenarios::label(ctx, scenario.0);
        }
    });
    out.kept = out.layer.clone().filter(|_| shot_alone);
    dev.prefs.graphics_developer = lab.developer;
    dev.keep_prefs(&gui.ctx);
    if scene_hidden {
        extra.open = false;
    }
    extra.sync(&mut capture, &mut focus);
    extra.typing = gui.ctx.egui_wants_keyboard_input();
    // Over a panel even with a button held: a right drag that starts on a panel does not turn the free camera.
    extra.pointer = gui.ctx.is_pointer_over_egui() || gui.ctx.egui_is_using_pointer();
    let drew_nothing = out.layer.as_ref().is_some_and(|layer| layer.meshes.is_empty());
    *settled = ui_gate::Settled::after_pass(
        drew_nothing,
        gui.ctx.egui_wants_pointer_input(),
        gui.ctx.egui_wants_keyboard_input(),
    );
}
