//! How busy the roads are and how many police there are. These are settings: they are kept for the next start as soon as they are
//! changed, and graphics presets carry them too.
use super::kit::{self, Fmt};
use crate::devtools::graphics_lab::{self, GraphicsLab};
use crate::extra_options::State;
use crate::settings::pursuit_options::{MAX_ACTIVE_COPS, MAX_WAVE_PERCENT};
use crate::settings::{self, Partial, PopulationPreset, PursuitOptions, Settings, TrafficPolicy, TrafficPreset};

/// The traffic of the world that is loaded, on or off.
pub(super) fn on_the_road(ui: &mut egui::Ui, state: &mut State) {
    kit::heading(ui, "Now");
    on_or_off(ui, state);
}

pub(super) fn on_or_off(ui: &mut egui::Ui, state: &mut State) {
    let mut traffic = !state.testing.traffic_off;
    if kit::toggle(ui, "Traffic", &mut traffic, true, "Off empties the roads at once, until you leave.") {
        state.testing.traffic_off = !traffic;
    }
}

pub(super) fn show(ui: &mut egui::Ui, settings: &mut Settings, status: Option<&str>) {
    let d = TrafficPolicy::default();
    kit::heading(ui, "Amount");
    let mut preset = settings.population_preset();
    let help = "Higher fills empty places with common cars, and faster. Rare cars stay rare.";
    let name = |preset: &PopulationPreset| preset.label().to_owned();
    if kit::pick_named(ui, "Traffic amount", &mut preset, &PopulationPreset::ALL[..3], None, name, help) {
        settings.select_population_preset(preset);
    }
    let help = "Cars at once, with you, the police and trailers. 0 turns traffic off.";
    kit::slider(
        ui,
        "Maximum traffic cars",
        &mut settings.traffic,
        0..=64,
        settings::DEFAULT_TRAFFIC,
        Fmt::NUMBER,
        help,
    );
    let policy = &mut settings.traffic_policy;
    let help = "Share of the normal number of cars. Lower it and cars leave as you drive on.";
    kit::slider(ui, "Traffic density", &mut policy.density_percent, 0..=100, d.density_percent, Fmt::PERCENT, help);
    kit::group(ui, "Replenishment", |ui| {
        let help = "Common cars take places that would stay empty.";
        kit::toggle(ui, "Fill with common cars", &mut policy.common_fill, d.common_fill, help);
        let value = &mut policy.common_rate_percent;
        kit::slider(ui, "Replenishment rate", value, 100..=300, d.common_rate_percent, Fmt::PERCENT, "");
    });
    kit::heading(ui, "Range");
    let mut preset = settings.traffic_preset();
    let help = "How far away cars appear and how long they stay. Reference is the original.";
    let name = |preset: &TrafficPreset| preset.label().to_owned();
    if kit::pick_named(ui, "Traffic range", &mut preset, &TrafficPreset::ALL[..2], None, name, help) {
        settings.select_traffic_preset(preset);
    }
    // What is changed by hand from here on makes the range one of the player's own.
    let before = settings.traffic_policy.range_only();
    let policy = &mut settings.traffic_policy;
    let help = "Stay while they are on the minimap, also out of view.";
    kit::toggle(ui, "Keep minimap cars", &mut policy.keep_on_minimap, d.keep_on_minimap, help);
    kit::group(ui, "Spawn and despawn", |ui| {
        kit::slider(ui, "Minimum spawn distance", &mut policy.spawn_min, 150..=1200, d.spawn_min, Fmt::METRES, "");
        let range = (policy.spawn_min + 50)..=1400;
        kit::slider(ui, "Maximum spawn distance", &mut policy.spawn_max, range, d.spawn_max, Fmt::METRES, "");
        let range = (policy.spawn_max + 200)..=2400;
        let help = "Beyond this, cars out of view are removed.";
        kit::slider(ui, "Despawn distance", &mut policy.retire_distance, range, d.retire_distance, Fmt::METRES, help);
        let value = &mut policy.offscreen_seconds;
        kit::slider(ui, "Despawn delay", value, 4..=30, d.offscreen_seconds, Fmt::SECONDS, "Seconds out of view.");
    });
    *policy = policy.sanitized();
    if before != settings.traffic_policy.range_only() {
        settings.traffic_policy.custom = true;
    }
    let lights = &mut settings.traffic_lights;
    let help = "Cars stop at red. Not in races and chases.";
    kit::toggle(ui, "Traffic lights", lights, settings::DEFAULT_TRAFFIC_LIGHTS, help);
    let help = "Cars signal turns and lane changes, and flash their hazards after a crash.";
    kit::toggle(ui, "Indicators", &mut settings.turn_signals, false, help);
    if kit::action(
        ui,
        "All of the above",
        "Reset",
        "The amount, the range, the lights and the indicators back to their defaults.",
    ) {
        settings.traffic = settings::DEFAULT_TRAFFIC;
        settings.traffic_policy = Default::default();
        settings.traffic_lights = settings::DEFAULT_TRAFFIC_LIGHTS;
        settings.turn_signals = false;
    }
    if let Some(status) = status {
        kit::group(ui, "What the traffic does now", |ui| kit::note(ui, status));
    }
}

/// How many police cars there are, and what a pursuit allows.
pub(super) fn police(ui: &mut egui::Ui, settings: &mut Settings) {
    kit::heading(ui, "Numbers");
    let help = "The share of patrol cars in traffic.";
    let share = settings::DEFAULT_COP_SHARE.0;
    kit::slider(ui, "Patrols", &mut settings.cop_share.0, 0..=100, share, Fmt::PERCENT, help);
    let options = &mut settings.pursuit_options;
    let d = PursuitOptions::default();
    let help = "Heat 10 takedowns and helicopters pay, and combos last 10 s. Off keeps the original's bugs.";
    kit::toggle(ui, "Bounty fixes", &mut options.bounty_fixes, d.bounty_fixes, help);
    let help = "Raises the original's limits below. The helicopter also stays with a chase at long range.";
    kit::toggle(ui, "Bigger pursuits", &mut options.enhanced, d.enhanced, help);
    if !options.enhanced {
        return;
    }
    let percent = Fmt::PERCENT.log();
    let help = "Times the original wave of 4 to 10 cars.";
    kit::slider(ui, "Cars per wave", &mut options.wave_percent, 100..=MAX_WAVE_PERCENT, d.wave_percent, percent, help);
    let help = "Only caps the waves: raise those first.";
    let value = &mut options.max_active_cops;
    kit::slider(ui, "Most police cars", value, 8..=MAX_ACTIVE_COPS, d.max_active_cops, Fmt::NUMBER.log(), help);
    let shown = Fmt::shown(|heat| match heat as u32 {
        0 => "By event".into(),
        heat => heat.to_string(),
    });
    kit::slider(
        ui,
        "Highest heat",
        &mut options.heat_cap,
        0..=10,
        d.heat_cap,
        shown,
        "The last pursuit stays at heat 6.",
    );
}

/// Keep what was changed, once the mouse is let go. `before`: the settings at the start of this pass.
pub(super) fn keep(ctx: &egui::Context, lab: &mut GraphicsLab, before: &Settings, now: &Settings) {
    let id = egui::Id::new("devtools_traffic_before");
    let from: Option<Settings> = ctx.data(|data| data.get_temp(id));
    let Some(changes) = changes(&from.unwrap_or(*before), now) else {
        ctx.data_mut(|data| data.remove::<Settings>(id));
        return;
    };
    if ctx.input(|i| i.pointer.any_down()) {
        ctx.data_mut(|data| data.insert_temp(id, from.unwrap_or(*before)));
        return;
    }
    ctx.data_mut(|data| data.remove::<Settings>(id));
    if let Err(error) = graphics_lab::save_elsewhere(lab, &changes) {
        log::warn!("the traffic settings were not saved: {error:#}");
    }
}

/// The numbers of these pages that differ, and only those: one that the launch gave stays out of the file.
fn changes(from: &Settings, to: &Settings) -> Option<Partial> {
    let changes = Partial {
        traffic: (from.traffic != to.traffic).then_some(to.traffic),
        traffic_policy: (from.traffic_policy != to.traffic_policy).then_some(to.traffic_policy),
        traffic_lights: (from.traffic_lights != to.traffic_lights).then_some(to.traffic_lights),
        turn_signals: (from.turn_signals != to.turn_signals).then_some(to.turn_signals),
        cop_share: (from.cop_share != to.cop_share).then_some(to.cop_share),
        pursuit_options: (from.pursuit_options != to.pursuit_options).then_some(to.pursuit_options),
        ..Default::default()
    };
    (changes != Partial::default()).then_some(changes)
}
