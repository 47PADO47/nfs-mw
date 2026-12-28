//! Which developer panel is up, and the ways in and out of them that need no keyboard: the devtools menu (F7), the vehicle panel (F11), the mods (F3),
//! a controller's back button, and the `devtools` console command (`docs/devtools-vehicle.md`).
//!
//! The console, the graphics lab, the extra options and the garage overlay keep their own state and their own keys (F12, F8, F5,
//! F6); this module only closes and opens them, one at a time, so a button can do what the keys do. The menu, the vehicle panel
//! and the mods are this module's own.

use bevy_app::{App, PreUpdate};
use bevy_ecs::prelude::*;
use bevy_ecs::system::SystemParam;
use bevy_input::{ButtonInput, InputSystems, keyboard::KeyCode};

use super::prefs::Prefs;
use super::{Console, GraphicsLab};
use crate::app::Host;
use crate::input::{MouseCapture, UiFocus};

/// A developer panel.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Panel {
    Menu,
    Console,
    GraphicsLab,
    ExtraOptions,
    Garage,
    Vehicle,
    Mods,
}

impl Panel {
    pub(crate) const ALL: [Self; 7] =
        [Self::Menu, Self::Console, Self::GraphicsLab, Self::ExtraOptions, Self::Garage, Self::Vehicle, Self::Mods];

    /// What the panel is called on the menu.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Menu => "Developer tools",
            Self::Console => "Console",
            Self::GraphicsLab => "Graphics",
            Self::ExtraOptions => "World",
            Self::Garage => "Cars",
            Self::Vehicle => "Vehicle",
            Self::Mods => "Mods",
        }
    }

    /// The word on its tab.
    pub(crate) fn tab(self) -> &'static str {
        match self {
            Self::Menu => "Home",
            other => other.label(),
        }
    }

    /// The key that opens it.
    pub(crate) fn key(self) -> &'static str {
        match self {
            Self::Menu => "F7",
            Self::Console => "F12",
            Self::GraphicsLab => "F8",
            Self::ExtraOptions => "F5",
            Self::Garage => "F6",
            Self::Vehicle => "F11",
            Self::Mods => "F3",
        }
    }

    /// The word the `devtools` console command takes.
    pub(crate) fn word(self) -> &'static str {
        match self {
            Self::Menu => "menu",
            Self::Console => "console",
            Self::GraphicsLab => "lab",
            Self::ExtraOptions => "extra",
            Self::Garage => "garage",
            Self::Vehicle => "vehicle",
            Self::Mods => "mods",
        }
    }

    pub(crate) fn of_word(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|panel| panel.word() == word)
    }
}

/// The pages of the vehicle panel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum VehiclePage {
    #[default]
    Parts,
    Appearance,
    Performance,
    Tuning,
    Lights,
    Setups,
    Gear,
}

impl VehiclePage {
    pub(crate) const ALL: [Self; 7] =
        [Self::Parts, Self::Appearance, Self::Performance, Self::Tuning, Self::Lights, Self::Setups, Self::Gear];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Parts => "Parts",
            Self::Appearance => "Appearance",
            Self::Performance => "Performance",
            Self::Tuning => "Tuning",
            Self::Lights => "Lights",
            Self::Setups => "Setups",
            Self::Gear => "Rider gear",
        }
    }

    pub(crate) fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|page| page.label().eq_ignore_ascii_case(name))
    }
}

/// What asks the panels to change.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Request {
    /// Open a panel and close the others; `from_menu`: back returns to the menu.
    Open { panel: Panel, from_menu: bool },
    /// Open a panel at the page of this name.
    Page { panel: Panel, page: &'static str },
    /// Close every panel.
    CloseAll,
    /// The controller's chord: close everything if anything is up, else open the menu.
    Toggle,
    /// The controller's back button, with nothing smaller to close first: leave the panel for the menu, or the menu for the game.
    Back,
}

/// The state of the devtools menu and the vehicle panel, and what the controller feeds the panels.
#[derive(Resource, Default)]
pub(crate) struct DevPanels {
    pub menu: bool,
    pub vehicle: bool,
    pub mods: bool,
    /// What the Mods panel remembers.
    pub(super) mods_panel: super::mods_panel::State,
    /// The page of the vehicle panel on show.
    pub page: VehiclePage,
    /// The page of the World panel on show.
    pub world_page: usize,
    pub(super) spawner: super::world_panel::Spawner,
    pub(super) prefs: Prefs,
    /// The preferences as they are on disk.
    kept_prefs: Prefs,
    /// How many times larger than the window's own scale the interface is drawn.
    pub zoom: f32,
    /// What the last change on the home page or the vehicle panel said.
    pub message: Option<String>,
    /// The page the console asked for, until the panel that has it is drawn.
    pub go_to: Option<(Panel, String)>,
    /// The panel the menu opened: back returns to the menu.
    from_menu: bool,
    active: bool,
    restore_capture: bool,
    requests: Vec<Request>,
    /// The egui events the controller made since the last pass (`pad_nav`).
    pub events: Vec<egui::Event>,
    /// A controller is connected, so the panels show its buttons.
    pub pad: bool,
    /// Buttons pressed by the `devtools press` console command, served like the controller's own.
    pub pressed: Vec<super::pad_nav::Button>,
    /// A button was pressed by the console: the panels show the controller's buttons as if one were connected.
    pub simulated: bool,
    /// What had the keyboard before a pass without the panels.
    focus: Option<egui::Id>,
}

impl DevPanels {
    pub(crate) fn request(&mut self, request: Request) {
        self.requests.push(request);
    }

    /// Take the size and the panel width from the preferences, for a window `height` points high. While the mouse is down the
    /// size stays, so its slider does not move away under the pointer.
    pub(super) fn follow_prefs(&mut self, ctx: &egui::Context, height: f32) {
        super::kit::with(ctx, |state| state.width = self.prefs.panel_width);
        if self.zoom == 0.0 || !ctx.input(|i| i.pointer.any_down()) {
            self.zoom = self.prefs.zoom(height);
        }
    }

    /// The keyboard focus is lost in a pass without the panels (`hidden`, for a picture): give it back in the next one.
    pub(super) fn keep_focus(&mut self, ctx: &egui::Context, hidden: bool) {
        if hidden {
            self.focus = ctx.memory(|memory| memory.focused());
            return;
        }
        if let Some(focus) = self.focus.take() {
            ctx.memory_mut(|memory| memory.request_focus(focus));
        }
    }

    /// Keep what the last pass changed of the preferences, once the mouse is let go.
    pub(super) fn keep_prefs(&mut self, ctx: &egui::Context) {
        self.prefs.panel_width = super::kit::with(ctx, |state| state.width);
        if self.prefs == self.kept_prefs || ctx.input(|i| i.pointer.any_down()) {
            return;
        }
        self.kept_prefs = self.prefs;
        if let Err(error) = self.prefs.save() {
            log::warn!("the developer tools preferences were not saved: {error:#}");
        }
    }

    /// Whether the menu, the vehicle panel or the mods are up.
    pub(crate) fn any(&self) -> bool {
        self.menu || self.vehicle || self.mods
    }
}

/// Everything that decides which panel is up.
#[derive(SystemParam)]
pub(super) struct Panels<'w> {
    pub state: ResMut<'w, DevPanels>,
    pub console: ResMut<'w, Console>,
    pub lab: ResMut<'w, GraphicsLab>,
    pub extra: ResMut<'w, super::extra_options::Overlay>,
    pub garage: ResMut<'w, crate::garage::Overlay>,
    pub capture: ResMut<'w, MouseCapture>,
    pub focus: ResMut<'w, UiFocus>,
    pub host: NonSendMut<'w, Host>,
}

impl Panels<'_> {
    /// The panel in front, if any.
    pub(crate) fn which(&self) -> Option<Panel> {
        let up = [
            (self.state.menu, Panel::Menu),
            (self.state.vehicle, Panel::Vehicle),
            (self.state.mods, Panel::Mods),
            (self.console.open, Panel::Console),
            (self.lab.open, Panel::GraphicsLab),
            (self.extra.open, Panel::ExtraOptions),
            (self.garage.open, Panel::Garage),
        ];
        up.into_iter().find(|(open, _)| *open).map(|(_, panel)| panel)
    }

    fn close_all(&mut self) {
        self.state.menu = false;
        self.state.vehicle = false;
        self.state.mods = false;
        self.state.from_menu = false;
        self.console.set_open(false, &mut self.capture, &mut self.focus);
        self.lab.close(&mut self.capture, &mut self.focus);
        self.extra.open = false;
        self.garage.set_open(false, &mut self.capture, &mut self.focus);
    }

    fn open(&mut self, panel: Panel, from_menu: bool) {
        // Closing it first would lose the draft of the garage, which does not open again while it holds the world still.
        if self.which() == Some(panel) {
            return;
        }
        self.close_all();
        self.state.message = None;
        self.state.from_menu = from_menu;
        match panel {
            Panel::Menu => self.state.menu = true,
            Panel::Vehicle => self.state.vehicle = true,
            Panel::Mods => self.state.mods = true,
            Panel::Console => self.console.set_open(true, &mut self.capture, &mut self.focus),
            Panel::GraphicsLab => self.lab.open_from_menu(&mut self.capture, &mut self.focus),
            Panel::ExtraOptions => {
                self.extra.open = true;
                if let Some(state) = self.host.scene.extra_options() {
                    state.hide_ui = false;
                }
            }
            Panel::Garage => self.open_garage(),
        }
    }

    fn open_garage(&mut self) {
        if self.host.scene.paused() {
            return;
        }
        let Some(model) = self.host.scene.garage() else { return };
        model.reset_draft();
        self.garage.menu = false;
        self.garage.set_open(true, &mut self.capture, &mut self.focus);
    }

    fn back(&mut self) {
        let Some(was) = self.which() else { return };
        if was == Panel::Mods && self.state.mods_panel.back() {
            return;
        }
        let return_to_menu = self.state.from_menu && was != Panel::Menu;
        self.close_all();
        if return_to_menu {
            self.open(Panel::Menu, false);
        }
    }

    /// One frame: the requests, then who has the keyboard and the mouse.
    pub(crate) fn run(&mut self) {
        // A normal shop owns its transaction: the tools stay out of it.
        let shop = self.garage.menu;
        for request in std::mem::take(&mut self.state.requests) {
            if shop {
                continue;
            }
            match request {
                Request::Open { panel, from_menu } => self.open(panel, from_menu),
                Request::Page { panel, page } => {
                    self.state.go_to = Some((panel, page.to_owned()));
                    self.open(panel, false);
                }
                Request::CloseAll => self.close_all(),
                Request::Toggle => match self.which() {
                    Some(_) => self.close_all(),
                    None => self.open(Panel::Menu, false),
                },
                Request::Back => self.back(),
            }
        }
        // A key opened a panel of its own over the menu or the vehicle panel: they give way.
        let other = self.console.open || self.lab.open || self.extra.open || self.garage.open;
        if other && self.state.any() {
            self.state.menu = false;
            self.state.vehicle = false;
            self.state.mods = false;
        }
        self.sync_focus(other);
    }

    /// The menu and the vehicle panel take the keyboard and the mouse while they are up, and give them back when they go.
    fn sync_focus(&mut self, other_open: bool) {
        if self.state.any() {
            if !self.state.active {
                self.state.active = true;
                self.state.restore_capture = self.capture.0;
            }
            self.capture.0 = false;
            self.focus.0 = true;
            return;
        }
        if !self.state.active {
            return;
        }
        self.state.active = false;
        self.capture.0 = self.state.restore_capture;
        self.focus.0 = other_open;
    }
}

/// F7 opens and closes the home page, F11 the vehicle panel and F3 the mods (unless F3 was chosen to hide the interface); the requests of the controller and the console are served.
/// Escape goes back like the controller's button; both leave a search before anything else.
fn apply(mut panels: Panels, mut keys: ResMut<ButtonInput<KeyCode>>, gui: Option<Res<crate::gui::Gui>>) {
    if panels.state.any() && keys.just_pressed(KeyCode::Escape) {
        keys.reset(KeyCode::Escape);
        panels.state.request(Request::Back);
    }
    if panels.state.requests.contains(&Request::Back) && gui.is_some_and(|gui| super::kit::leave_search(&gui.ctx)) {
        panels.state.requests.retain(|request| *request != Request::Back);
    }
    let hides = panels.host.scene.extra_options().is_some_and(|state| state.camera.hide_ui_key == Panel::Mods.key());
    for (key, panel) in [(KeyCode::F7, Panel::Menu), (KeyCode::F11, Panel::Vehicle), (KeyCode::F3, Panel::Mods)] {
        if !keys.just_pressed(key) || (hides && panel == Panel::Mods) {
            continue;
        }
        keys.reset(key);
        let request = match panels.which() == Some(panel) {
            true => Request::CloseAll,
            false => Request::Open { panel, from_menu: false },
        };
        panels.state.request(request);
    }
    panels.run();
}

pub(super) fn build(app: &mut App) {
    let prefs = Prefs::load();
    app.insert_resource(DevPanels { prefs, kept_prefs: prefs, ..DevPanels::default() }).add_systems(
        PreUpdate,
        (super::pad_nav::collect, apply)
            .chain()
            .after(InputSystems)
            .after(super::extra_options::toggle)
            .before(crate::input::update_actions),
    );
}

#[cfg(test)]
#[path = "panels_tests.rs"]
mod tests;
