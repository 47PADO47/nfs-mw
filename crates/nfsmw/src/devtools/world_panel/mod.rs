//! The F5 panel: what happens in the world. The weather, the camera, places to go, the traffic, the police, cars to put on the
//! road, options for testing, and the overlays. It asks; `devtools::run_ui` hands what is asked to the scene.

mod apply;
mod camera;
mod carbon;
mod overlays;
mod places;
mod police;
pub(super) mod quick;
mod spawn;
mod testing;
#[cfg(test)]
mod tests;
mod traffic;

use super::graphics_lab::{self, GraphicsLab};
use super::kit::{self, Dock, Shell};
use super::prefs::Prefs;
use super::shot::Shot;
use crate::extra_options::{Action, State};
use crate::settings::Settings;
pub(super) use apply::{option, run};
pub(super) use overlays::save as save_overlays;
pub(super) use spawn::Spawner;

const PAGES: [&str; 8] = ["Weather", "Camera", "Places", "Traffic", "Police", "Spawn", "Testing", "Overlays"];
const TRAFFIC: usize = 3;
const POLICE: usize = 4;
const OVERLAYS: usize = 7;

/// What the panel asks for.
pub(super) enum Ask {
    Option(Action),
    /// A console line of the scene.
    Command(String),
    CopyShot,
}

/// What the panel reads and changes. The world's part is `None` while none is loaded.
pub(super) struct View<'a> {
    pub state: Option<&'a mut State>,
    pub lab: &'a mut GraphicsLab,
    pub settings: &'a mut Settings,
    pub prefs: &'a mut Prefs,
    pub spawner: &'a mut Spawner,
    pub shot: &'a Shot,
    /// What the traffic does now, while its page is up.
    pub traffic: Option<String>,
    pub status: String,
}

/// The page called `name`, for the `devtools` command.
pub(super) fn page_named(name: &str) -> Option<usize> {
    PAGES.iter().position(|page| page.eq_ignore_ascii_case(name))
}

/// Whether the page shows what the traffic does.
pub(super) fn shows_traffic(page: usize) -> bool {
    page == TRAFFIC
}

pub(super) fn show(ctx: &egui::Context, page: &mut usize, mut view: View) -> Vec<Ask> {
    let mut asks = Vec::new();
    let before = *view.settings;
    let message = view.state.as_ref().and_then(|state| state.message.clone());
    let shell = Shell {
        panel: super::panels::Panel::ExtraOptions,
        sections: &PAGES,
        status: view.status.clone(),
        message: message.as_deref(),
        dock: Dock::Left,
    };
    shell.show(
        ctx,
        page,
        |_| {},
        |ui, at| {
            let search = kit::searching(ui.ctx());
            for page in (0..PAGES.len()).filter(|page| search || *page == at) {
                show_page(ui, page, &mut view, &mut asks);
            }
        },
    );
    traffic::keep(ctx, view.lab, &before, view.settings);
    asks
}

fn show_page(ui: &mut egui::Ui, page: usize, view: &mut View, asks: &mut Vec<Ask>) {
    if page == OVERLAYS {
        overlays::show(ui, view, asks);
        return;
    }
    world_page(ui, page, view, asks);
    // Their numbers are settings: they can be changed without a world, and when others are playing too.
    match page {
        TRAFFIC => traffic::show(ui, view.settings, view.traffic.as_deref()),
        POLICE => traffic::police(ui, view.settings),
        _ => {}
    }
}

/// The part of a page that acts on the world that is loaded.
fn world_page(ui: &mut egui::Ui, page: usize, view: &mut View, asks: &mut Vec<Ask>) {
    let Some(state) = view.state.as_deref_mut() else {
        let note = match page {
            TRAFFIC | POLICE => "Start driving for the rest of this page.",
            _ => "Start driving to use this page.",
        };
        if !kit::searching(ui.ctx()) {
            kit::note(ui, note);
        }
        return;
    };
    let mut actions = Vec::new();
    kit::needs(ui, state.local_allowed, "Only when playing alone.", |ui| match page {
        0 => {
            if let Some(changed) = graphics_lab::weather_page(ui, view.lab, view.settings) {
                actions.push(Action::Environment(changed));
            }
        }
        1 => camera::show(ui, state, view.settings, &mut actions),
        2 => {
            places::show(ui, state, &mut actions);
            carbon::show(ui, &mut actions);
        }
        TRAFFIC => traffic::on_the_road(ui, state),
        POLICE => police::show(ui, state, &mut actions, asks),
        5 => spawn::show(ui, state, view.spawner, asks),
        _ => testing::show(ui, state, view.settings, &mut actions, asks),
    });
    asks.extend(actions.into_iter().map(Ask::Option));
}
