//! Running the console commands of the developer tools.

use super::dev_parse::{DevCommand, DevtoolsCommand, GearCommand, VehicleCommand};
use crate::app::{Host, Picture};
use crate::devtools::car_list::{Kind, kind_of};
use crate::devtools::hud_scenarios;
use crate::devtools::panels::{DevPanels, Panel, Request};
use crate::devtools::picture;
use crate::devtools::shot::Shot;
use crate::devtools::vehicle;
use crate::garage::options::{Change, VehicleOptions};

const NONE: &str = "no vehicle on show (drive starts one in the world; view-car shows one)";

/// Runs `command`. `then`: the lines that run right after it.
pub(super) fn run(
    command: DevCommand,
    host: &mut Host,
    dev: &mut DevPanels,
    then: &mut Vec<String>,
) -> Result<String, String> {
    match command {
        DevCommand::Shot(None) => Ok(Shot::of(host.scene.as_mut()).line()),
        DevCommand::Shot(Some(shot)) => {
            let now = Shot::of(host.scene.as_mut());
            then.extend(shot.commands(now.car.as_deref()));
            Ok(String::new())
        }
        DevCommand::ShotOf(file) => {
            then.push(picture::line_of(&file)?);
            Ok(String::new())
        }
        DevCommand::Picture { file, clean } => {
            let path = picture::file(file.as_deref())?;
            let said = path.display().to_string();
            host.picture = Some(Picture::new(path, clean));
            Ok(said)
        }
        DevCommand::Spawn { car, place } => {
            then.push(spawn(&car, &place, host));
            Ok(String::new())
        }
        DevCommand::Scenario(scenario) => {
            hud_scenarios::switch(scenario);
            Ok(scenario.name().to_owned())
        }
        // `exec` answers it: the switches are settings.
        DevCommand::Surfaces { .. } | DevCommand::Night { .. } | DevCommand::Rays(_) => Ok(String::new()),
        DevCommand::Lines(lines) => {
            then.extend(lines);
            Ok(String::new())
        }
        DevCommand::Vehicle(command) => run_vehicle(command, host, dev),
        DevCommand::Gear(command) => run_gear(command, host),
        DevCommand::Devtools(command) => run_devtools(command, host, dev),
    }
}

/// The line that puts `car` on the road: a police car comes from the pursuit, any other from the traffic.
fn spawn(car: &str, place: &[String], host: &mut Host) -> String {
    let dir = host.scene.vehicle().and_then(|scene| scene.install_dir());
    let tables = dir.and_then(|dir| nfsmw_data::car::CarTables::load(dir).ok());
    match kind_of(car, tables.as_ref()) {
        Kind::Police | Kind::ModPolice(_) if !place.iter().any(|word| word == "parked") => format!("pursuit cop {car}"),
        _ => format!("traffic spawn {car} {}", place.join(" ")),
    }
}

fn run_vehicle(command: VehicleCommand, host: &mut Host, dev: &mut DevPanels) -> Result<String, String> {
    let change = match command {
        VehicleCommand::Panel => {
            dev.request(Request::Open { panel: Panel::Vehicle, from_menu: false });
            return Ok("the vehicle panel is open (F11 closes it)".into());
        }
        VehicleCommand::Slots => return Ok(options(host)?.slots_text()),
        VehicleCommand::Groups => return Ok(options(host)?.groups_text()),
        VehicleCommand::Set { slot, choice } => Change::Set { slot, choice },
        VehicleCommand::Reset => Change::Reset,
        VehicleCommand::Group { name, on: Some(on) } => Change::Group { name, on },
        VehicleCommand::Group { name, on: None } => Change::ResetGroup(name),
        VehicleCommand::Color(color) => Change::Color(color),
    };
    let renderer = host.renderer.as_mut().ok_or("the renderer is not ready")?;
    let scene = host.scene.vehicle().ok_or(NONE)?;
    scene.change(renderer.as_mut(), &change)
}

fn options(host: &mut Host) -> Result<VehicleOptions, String> {
    host.scene.vehicle().and_then(|scene| scene.options()).ok_or_else(|| NONE.to_owned())
}

fn run_gear(command: GearCommand, host: &mut Host) -> Result<String, String> {
    vehicle::ensure_gear_catalogue(host.scene.vehicle().and_then(|scene| scene.install_dir()));
    match command {
        GearCommand::List => vehicle::gear_list(),
        GearCommand::Set { part, choice } => vehicle::set_gear(part, &choice),
        GearCommand::Stock => vehicle::stock_gear(),
    }
}

fn run_devtools(command: DevtoolsCommand, host: &mut Host, dev: &mut DevPanels) -> Result<String, String> {
    match command {
        DevtoolsCommand::Close => {
            dev.request(Request::CloseAll);
            Ok(String::new())
        }
        DevtoolsCommand::Press(button) => {
            dev.pressed.push(button);
            dev.simulated = true;
            Ok(String::new())
        }
        DevtoolsCommand::Open(Panel::Garage, _) if host.scene.garage().is_none() => {
            Err("this scene has no garage".to_owned())
        }
        DevtoolsCommand::Open(panel, page) => {
            dev.go_to = page.map(|page| (panel, page));
            dev.request(Request::Open { panel, from_menu: false });
            Ok(format!("{} ({})", panel.label(), panel.key()))
        }
    }
}
