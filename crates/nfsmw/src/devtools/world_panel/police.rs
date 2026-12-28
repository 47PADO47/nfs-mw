//! Pursuits: starting and ending one, the heat, and comparing with the original.
use super::Ask;
use super::kit::{self, Fmt};
use crate::extra_options::{Action, State, reference};

pub(super) fn show(ui: &mut egui::Ui, state: &mut State, actions: &mut Vec<Action>, asks: &mut Vec<Ask>) {
    kit::heading(ui, "Pursuit");
    on_or_off(ui, state);
    kit::needs(ui, !state.testing.police_off, "The police are off.", |ui| {
        let help = "Page Up and Page Down change it while driving.";
        kit::slider(ui, "Heat", &mut state.testing.heat, 1..=10, 1, Fmt::NUMBER, help);
        if let Some(note) = reference::heat_note(state.testing.heat) {
            kit::note(ui, &format!("Heat {}: {note}.", state.testing.heat));
        }
        kit::toggle(ui, "Lock the heat", &mut state.testing.lock_heat, false, "A pursuit stays at this heat.");
        let help = "Set heat gives the running pursuit this heat.";
        match kit::buttons(ui, "Pursuit", &["Start", "Set heat", "End"], help) {
            Some(0) => actions.push(Action::StartPursuit),
            Some(1) => actions.push(Action::SetHeat),
            Some(_) => actions.push(Action::EndPursuit),
            None => {}
        }
        let help = "A roadblock stands 250 m ahead. The helicopter joins a running pursuit. A 911 call sends a patrol.";
        if let Some(at) = kit::buttons(ui, "Send", &["Roadblock", "Helicopter", "911 call"], help) {
            asks.push(Ask::Command(["roadblock", "pursuit heli", "pursuit 911"][at].to_owned()));
        }
    });
    kit::group(ui, "Heat outside a career", |ui| {
        let bin = Fmt::shown(|bin| match bin as i32 {
            0 => "Sandbox".to_owned(),
            bin => format!("Blacklist {bin}"),
        });
        let help = "How fast the heat climbs and where it stops: as in a career at that rival. From the next pursuit.";
        kit::slider(ui, "Climbs as at", &mut state.testing.career_bin, 0..=15, 0, bin, help);
    });
    kit::group(ui, "Compare with the original", |ui| {
        spots(ui, state, actions);
        trace(ui, state, actions);
    });
}

pub(super) fn on_or_off(ui: &mut egui::Ui, state: &mut State) {
    let mut police = !state.testing.police_off;
    if kit::toggle(ui, "Police", &mut police, true, "Off removes every police car and prevents pursuits.") {
        state.testing.police_off = !police;
    }
}

fn spots(ui: &mut egui::Ui, state: &mut State, actions: &mut Vec<Action>) {
    if state.bounty_spots.is_empty() {
        kit::note(ui, "The bounty places are not loaded.");
        return;
    }
    let Some(mut selected) = state.bounty_selected.or_else(|| reference::default_spot(&state.bounty_spots)) else {
        return;
    };
    let numbers: Vec<i32> = state.bounty_spots.iter().map(|spot| spot.number).collect();
    let name = |number: &i32| reference::row_text(&state.bounty_spots, *number);
    let help = "The places of the bounty sheet in the safehouse.";
    kit::pick_named(ui, "Bounty place", &mut selected, &numbers, None, name, help);
    state.bounty_selected = Some(selected);
    let help = "Puts the car on the marker as the original does. Pursue starts a pursuit there at the heat above.";
    let asked = kit::buttons(ui, "Jump there", &["Jump", "Jump and pursue"], help);
    if let Some(at) = asked {
        actions.push(Action::JumpToSpot { number: selected, pursuit: at == 1 && !state.testing.police_off });
    }
    if let Some((number, _)) = state.pending_jump {
        kit::note(ui, &format!("Loading {}.", reference::row_text(&state.bounty_spots, number)));
    }
    if let Some((number, [x, y], heading)) = state.landed {
        let place = reference::row_text(&state.bounty_spots, number);
        kit::note(ui, &format!("At {place}: {x:.0}, {y:.0}, heading {heading:.0}°."));
    }
}

fn trace(ui: &mut egui::Ui, state: &State, actions: &mut Vec<Action>) {
    let view = &state.trace;
    let mut recording = view.recording;
    let help = "Writes where every police car is, 20 times a second, and what happens.";
    if kit::toggle(ui, "Record the pursuit", &mut recording, None, help) {
        actions.push(Action::PursuitTrace(recording));
    }
    if view.recording || view.samples > 0 {
        let text = format!("{} samples, {} events, {} lost", view.samples, view.events, view.dropped);
        kit::stat(ui, "Recorded", &text);
    }
    match view.session.as_ref().or(view.root.as_ref()) {
        Some(folder) => kit::note(ui, &folder.display().to_string()),
        None => kit::note(ui, "There is no folder to write to."),
    }
    if let Some(error) = &view.error {
        kit::warn(ui, error);
    }
}
