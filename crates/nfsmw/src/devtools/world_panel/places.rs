//! Going somewhere, and keeping a place or a view.
use super::kit::{self, Asked, Entry, Fmt};
use crate::extra_options::{Action, State};

pub(super) fn show(ui: &mut egui::Ui, state: &mut State, actions: &mut Vec<Action>) {
    kit::heading(ui, "Go to");
    let help = "The car is put on the nearest road and stops. Not during a race.";
    if kit::action(ui, "The GPS destination", "Go", help) {
        actions.push(Action::Marker);
    }
    kit::needs(ui, state.previous_location.is_some(), "You have not jumped anywhere yet.", |ui| {
        if kit::action(ui, "Back to where I was", "Go", "Where the car stood before the last jump.") {
            actions.push(Action::Return);
        }
    });
    kit::group(ui, "Map position", |ui| {
        let [x, y] = &mut state.coordinates;
        kit::slider(ui, "X", x, -6000.0..=6000.0, None, Fmt::NUMBER, "");
        kit::slider(ui, "Y", y, -6000.0..=6000.0, None, Fmt::NUMBER, "");
        if kit::action(ui, "This position", "Go", help) {
            actions.push(Action::Teleport(state.coordinates, None));
        }
    });
    kit::heading(ui, "Keep");
    kit::text(ui, "Name", &mut state.name, "Name it first", "The same name replaces the old one.");
    kit::needs(ui, !state.name.trim().is_empty(), "Give it a name first.", |ui| {
        let asked =
            kit::buttons(ui, "Save", &["Place", "View"], "A place is where the car stands. A view is the camera.");
        match asked {
            Some(0) => actions.push(Action::SaveLocation),
            Some(_) => actions.push(Action::SaveBookmark),
            None => {}
        }
    });
    kit::toggle(ui, "Views follow the car", &mut state.relative, false, "New views move and turn with the car.");
    places(ui, state, actions);
    views(ui, state, actions);
}

fn places(ui: &mut egui::Ui, state: &State, actions: &mut Vec<Action>) {
    if state.locations.is_empty() {
        return;
    }
    kit::heading(ui, "Places");
    let entries: Vec<Entry> = state
        .locations
        .iter()
        .map(|place| Entry {
            name: place.name.clone(),
            detail: format!("{:.0}, {:.0}", place.position[0], place.position[1]),
            removable: true,
            ..Default::default()
        })
        .collect();
    match kit::list(ui, "places", &entries, "Puts the car there, facing the same way.") {
        Some(Asked::Take(at)) => {
            let place = &state.locations[at];
            actions.push(Action::Teleport(place.position, Some(place.heading)));
        }
        Some(Asked::Remove(at)) => actions.push(Action::DeleteLocation(at)),
        Some(Asked::Vary { .. }) | None => {}
    }
}

fn views(ui: &mut egui::Ui, state: &State, actions: &mut Vec<Action>) {
    if state.bookmarks.is_empty() {
        return;
    }
    kit::heading(ui, "Views");
    kit::needs(ui, state.selected_bookmark.is_some(), "No saved view is on.", |ui| {
        if kit::action(ui, "Driving camera", "Back", "") {
            actions.push(Action::Center);
        }
    });
    let chosen = state.selected_bookmark.as_ref().map(|view| view.name.as_str());
    let entries: Vec<Entry> = state
        .bookmarks
        .iter()
        .map(|view| Entry {
            name: view.name.clone(),
            detail: match view.relative {
                true => "with the car".into(),
                false => "fixed".into(),
            },
            chosen: chosen == Some(view.name.as_str()),
            removable: true,
            ..Default::default()
        })
        .collect();
    match kit::list(ui, "views", &entries, "Shows the game from there.") {
        Some(Asked::Take(at)) => actions.push(Action::LoadBookmark(at)),
        Some(Asked::Remove(at)) => actions.push(Action::DeleteBookmark(at)),
        Some(Asked::Vary { .. }) | None => {}
    }
}
