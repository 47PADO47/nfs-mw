//! The home page of the developer tools: what is wanted most often, one press away, and the way to every panel.

use super::graphics_lab::{GraphicsLab, quick_weather};
use super::kit::{self, Dock, Shell};
use super::metrics::ShowMetrics;
use super::panels::Panel;
use super::world_panel::quick;
use crate::extra_options::{Action, State};
use crate::settings::Settings;

/// What a row of the page asks for.
pub(crate) enum MenuAction {
    Open(Panel),
    Metrics(ShowMetrics),
    /// The shot line on or off.
    Shot(bool),
    CopyShot,
    /// A picture without the panels.
    Picture,
    /// A performance trace: start it, or stop the one that runs.
    ToggleTrace,
    /// Something of the world.
    Option(Action),
    /// What went wrong, to say.
    Failed(String),
}

/// What the page shows and changes.
pub(crate) struct MenuView<'a> {
    /// The world's options; `None` while none is loaded.
    pub state: Option<&'a mut State>,
    pub lab: &'a mut GraphicsLab,
    pub settings: &'a mut Settings,
    /// The scene has a garage to open.
    pub garage: bool,
    pub shot: bool,
    pub recording: bool,
    /// The name of a `--hud-scenario` run.
    pub scenario: Option<&'static str>,
    pub status: String,
    pub message: Option<String>,
}

/// The panels, with what is in them.
const PANELS: [(Panel, &str); 6] = [
    (Panel::ExtraOptions, "weather, camera, places, police, traffic"),
    (Panel::Garage, "cars to drive, exhaust flames"),
    (Panel::GraphicsLab, "quality, light, materials, effects"),
    (Panel::Vehicle, "parts, paint, tuning, setups"),
    (Panel::Mods, "switches, settings, what each changes"),
    (Panel::Console, "every command"),
];

pub(crate) fn show(ctx: &egui::Context, mut view: MenuView) -> Vec<MenuAction> {
    let mut actions = Vec::new();
    let message = view.message.take();
    let shell = Shell {
        panel: Panel::Menu,
        sections: &["Home"],
        status: view.status.clone(),
        message: message.as_deref(),
        dock: Dock::Left,
    };
    shell.show(
        ctx,
        &mut 0,
        |_| {},
        |ui, _| {
            world(ui, &mut view, &mut actions);
            overlays(ui, &view, &mut actions);
            kit::heading(ui, "Panels");
            for (panel, what) in PANELS {
                let open = panel != Panel::Garage || view.garage;
                kit::needs(ui, open, "Needs a car to change: start driving first.", |ui| {
                    let label = format!("{}  {}", panel.label(), panel.key());
                    if kit::link(ui, &label, what, "") {
                        actions.push(MenuAction::Open(panel));
                    }
                });
            }
            if let Some(name) = view.scenario {
                kit::note(ui, &format!("HUD scenario running: {name}"));
            }
        },
    );
    actions
}

fn overlays(ui: &mut egui::Ui, view: &MenuView, actions: &mut Vec<MenuAction>) {
    kit::heading(ui, "On screen");
    let mut level = view.settings.show_metrics;
    if metrics_row(ui, &mut level) {
        actions.push(MenuAction::Metrics(level));
    }
    let mut shot = view.shot;
    if kit::toggle(ui, "Shot info", &mut shot, None, SHOT_HELP) {
        actions.push(MenuAction::Shot(shot));
    }
    let help = "Picture: saved without the panels. Copy: the shot line, to paste in the console later.";
    match kit::buttons(ui, "This view", &["Picture", "Copy"], help) {
        Some(0) => actions.push(MenuAction::Picture),
        Some(_) => actions.push(MenuAction::CopyShot),
        None => {}
    }
    let verb = match view.recording {
        true => "Stop",
        false => "Record",
    };
    if kit::action(ui, "Performance trace", verb, "F9 does the same while playing.") {
        actions.push(MenuAction::ToggleTrace);
    }
}

pub(super) const SHOT_HELP: &str =
    "The camera, car, place and weather as one line. With it in a screenshot, the same picture can be taken again.";

/// The row that sets how much the performance overlay shows.
pub(super) fn metrics_row(ui: &mut egui::Ui, level: &mut ShowMetrics) -> bool {
    let all = [ShowMetrics::Off, ShowMetrics::Basic, ShowMetrics::Advanced];
    let name = |level: &ShowMetrics| match level {
        ShowMetrics::Off => "Off".to_owned(),
        ShowMetrics::Basic => "Small".to_owned(),
        ShowMetrics::Advanced => "Detailed".to_owned(),
    };
    kit::pick_named(ui, "Performance", level, &all, None, name, "Frame rate; Detailed adds the graph, CPU and GPU.")
}

/// The time, the weather and what is switched most often while driving.
fn world(ui: &mut egui::Ui, view: &mut MenuView, actions: &mut Vec<MenuAction>) {
    let mut none = State::default();
    let (state, missing) = match view.state.as_deref_mut() {
        None => (&mut none, "Start driving first."),
        Some(state) if !state.local_allowed => (state, "Only when playing alone."),
        Some(state) => (state, ""),
    };
    let mut asked = Vec::new();
    kit::heading(ui, "Time and weather");
    kit::needs(ui, missing.is_empty(), missing, |ui| {
        asked.extend(quick_weather(ui, view.lab, view.settings).map(Action::Environment));
    });
    actions.extend(quick::view(ui, view.settings).map(MenuAction::Failed));
    kit::needs(ui, missing.is_empty(), missing, |ui| quick::driving(ui, state, &mut asked));
    actions.extend(asked.into_iter().map(MenuAction::Option));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::devtools::kit::driver;

    #[test]
    fn every_panel_has_a_word_and_a_key_and_the_word_finds_it_again() {
        for panel in Panel::ALL {
            assert_eq!(Panel::of_word(panel.word()), Some(panel));
            assert!(!panel.key().is_empty() && !panel.label().is_empty());
        }
        assert_eq!(Panel::of_word("nothing"), None);
    }

    #[test]
    fn the_page_leads_to_every_other_panel() {
        for panel in Panel::ALL.into_iter().filter(|panel| *panel != Panel::Menu) {
            assert!(PANELS.iter().any(|(listed, _)| *listed == panel), "{panel:?}");
        }
    }

    struct Home {
        ctx: egui::Context,
        state: State,
        lab: GraphicsLab,
        settings: Settings,
        asked: Vec<MenuAction>,
    }

    impl Home {
        fn new() -> Self {
            Self {
                ctx: egui::Context::default(),
                state: State { local_allowed: true, ..Default::default() },
                lab: GraphicsLab::seeing(crate::viewer::Environment::default()),
                settings: Settings::from(crate::settings::Partial::default()),
                asked: Vec::new(),
            }
        }

        fn pass(&mut self, events: Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape> {
            driver::pass(&self.ctx, events, |ctx| {
                let view = MenuView {
                    state: Some(&mut self.state),
                    lab: &mut self.lab,
                    settings: &mut self.settings,
                    garage: true,
                    shot: false,
                    recording: false,
                    scenario: None,
                    status: String::new(),
                    message: None,
                };
                self.asked.extend(show(ctx, view));
            })
        }

        fn choose(&mut self, label: &str, choice: &str) -> Option<crate::viewer::Environment> {
            self.asked.clear();
            driver::choose(&mut |events| self.pass(events), label, choice);
            self.asked.iter().find_map(|action| match action {
                MenuAction::Option(Action::Environment(value)) => Some(*value),
                _ => None,
            })
        }

        fn click(&mut self, label: &str) {
            driver::click(&mut |events| self.pass(events), label);
        }
    }

    #[test]
    fn one_press_sets_the_hour_the_clouds_and_the_rain() {
        let mut home = Home::new();
        home.settings.appearance.lighting.full_day_night = false;
        let storm = home.choose("By day", "Storm").expect("the world is told");
        assert_eq!((storm.hour, storm.cloud_override), (15.0, Some(1.0)));
        assert_eq!((home.settings.always_rain, home.settings.rain_amount.0), (true, 100));
        assert!(!home.settings.appearance.lighting.full_day_night, "the day needs no nights");
        let night = home.choose("By night", "Clear").expect("the world is told");
        assert_eq!((night.hour, night.cloud_override), (22.0, Some(0.0)));
        assert_eq!(home.settings.rain_amount.0, 0);
        assert!(home.settings.appearance.lighting.full_day_night, "or it would stay dusk");
    }

    #[test]
    fn the_clouds_the_rain_and_the_switches_are_set_apart() {
        let mut home = Home::new();
        let grey = home.choose("Clouds", "Overcast").expect("the world is told");
        assert_eq!(grey.cloud_override, Some(1.0));
        assert!(!home.settings.always_rain);
        assert!(home.choose("Rain", "Light").is_none(), "the rain is a setting");
        assert_eq!((home.settings.always_rain, home.settings.rain_amount.0), (true, 50));
        home.click("Police");
        home.click("Endless nitrous");
        assert!(home.state.testing.police_off && home.state.testing.unlimited_nos);
        assert!(!home.state.testing.traffic_off);
        home.state.local_allowed = false;
        home.click("Police");
        assert!(home.state.testing.police_off, "nothing changes when others play too");
    }
}
