//! Help for testing: endless nitrous, repairs, damage, and sets of these options under a name.
use super::Ask;
use super::kit;
use crate::extra_options::{Action, Overrides, State};
use crate::settings::{Partial, Settings, physics_rate};

pub(super) fn show(
    ui: &mut egui::Ui,
    state: &mut State,
    settings: &mut Settings,
    actions: &mut Vec<Action>,
    asks: &mut Vec<Ask>,
) {
    kit::heading(ui, "Car");
    endless(ui, state);
    car(ui, actions);
    if let Some(at) = kit::buttons(ui, "Damage", &["Light", "Heavy"], "Hits every side of the car. Repair undoes it.") {
        let severity = [2, 5][at];
        asks.extend((0..10).map(|zone| Ask::Command(format!("damage {zone} {severity} glass"))));
    }
    kit::heading(ui, "World");
    pause(ui, state);
    let before = settings.physics_rate_hz;
    let help = "Steps of the simulation a second. 60 is right; 144 is to compare with.";
    kit::pick_named(
        ui,
        "Physics",
        &mut settings.physics_rate_hz,
        &[60, 144],
        60,
        |rate| physics_rate::label(*rate).to_owned(),
        help,
    );
    if before != settings.physics_rate_hz {
        let changes = Partial { physics_rate_hz: Some(settings.physics_rate_hz), ..Default::default() };
        state.message = Settings::save(&changes).err().map(|error| error.to_string());
    }
    kit::heading(ui, "Everything here at once");
    kit::note(ui, "These options last until the game closes.");
    if let Some(at) = kit::buttons(ui, "Set up for", &["Empty", "Pursuit", "Pictures"], "") {
        let clear = Overrides { traffic_off: true, police_off: true, ..Default::default() };
        state.testing = match at {
            0 => clear,
            1 => Overrides { lock_heat: true, heat: 3, unlimited_nos: true, ..Default::default() },
            _ => Overrides { paused: true, ..clear },
        };
        if at == 1 {
            actions.push(Action::StartPursuit);
        }
    }
    kit::needs(ui, state.testing.active() || state.restore_environment.is_some(), "Nothing is changed.", |ui| {
        if kit::action(ui, "Back to normal", "Clear", "Turns off every testing option and gives the weather back.") {
            actions.push(Action::Clear);
        }
    });
    profiles(ui, state);
    config(ui, state, actions);
}

pub(super) fn endless(ui: &mut egui::Ui, state: &mut State) {
    let help = "The car needs a nitrous kit.";
    kit::toggle(ui, "Endless nitrous", &mut state.testing.unlimited_nos, false, help);
    kit::toggle(ui, "Endless Speedbreaker", &mut state.testing.unlimited_breaker, false, "");
}

pub(super) fn car(ui: &mut egui::Ui, actions: &mut Vec<Action>) {
    let help = "Refill fills nitrous and Speedbreaker. To road puts the car on the nearest road.";
    match kit::buttons(ui, "Car", &["Repair", "Refill", "To road"], help) {
        Some(0) => actions.push(Action::Repair),
        Some(1) => actions.push(Action::Refill),
        Some(_) => actions.push(Action::Recover),
        None => {}
    }
}

pub(super) fn pause(ui: &mut egui::Ui, state: &mut State) {
    kit::toggle(ui, "Pause the world", &mut state.testing.paused, false, "The camera still moves.");
}

fn profiles(ui: &mut egui::Ui, state: &mut State) {
    use crate::preset_store::Action as Kept;
    kit::group(ui, "Saved sets", |ui| match state.profiles.show(ui, "testing-presets.toml") {
        Some(Kept::Save) => state.profiles.save(toml::to_string(&state.testing).map_err(Into::into)),
        Some(Kept::Load) => {
            let result = state.profiles.load().and_then(|text| {
                let value: Overrides = toml::from_str(&text)?;
                value.validate()?;
                state.testing = value;
                Ok("These testing options are on.".into())
            });
            state.profiles.report(result);
        }
        None => {}
    });
}

fn config(ui: &mut egui::Ui, state: &mut State, actions: &mut Vec<Action>) {
    kit::group(ui, "Settings files", |ui| {
        let Some(path) = Settings::config_path() else { return };
        kit::note(ui, &path.display().to_string());
        let help = "Reload reads places, views and camera preferences again after you edited the file.";
        match kit::buttons(ui, "Config folder", &["Open", "Reload"], help) {
            Some(0) => state.message = open_folder(&path).err(),
            Some(_) => actions.push(Action::Reload),
            None => {}
        }
    });
}

fn open_folder(path: &std::path::Path) -> Result<(), String> {
    let folder = path.parent().ok_or("There is no config folder")?;
    let opener = match std::env::consts::OS {
        "windows" => "explorer.exe",
        "macos" => "open",
        _ => "xdg-open",
    };
    std::process::Command::new(opener).arg(folder).spawn().map(|_| ()).map_err(|error| error.to_string())
}
