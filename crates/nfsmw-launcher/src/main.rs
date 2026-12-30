//! The launcher: finds the player's own game files, sets what matters before the first start, keeps the mods, looks for updates and
//! starts the game (docs/launcher.md). It is a program of its own beside `nfsmw`, so it opens at once and still opens when the game does
//! not.

#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

mod actions;
mod app;
mod choices;
mod config;
mod exchange;
mod front;
mod game_files;
mod i18n;
mod icon;
mod import;
mod job;
mod library;
mod mod_files;
mod mw2012;
mod order;
mod pad;
mod paths;
mod play;
mod report;
mod safe_path;
mod shot;
mod sources;
mod switches;
mod ui;
mod updater;
mod updates;
mod vendor;
mod versions;
mod xbox;

use std::process::Command;

use eframe::egui::{ViewportBuilder, vec2};

fn main() -> anyhow::Result<()> {
    let mode = std::env::args().nth(1);
    if mode.as_deref() == Some("--finish-update") {
        return updater::transaction::worker();
    }
    let updated = mode.as_deref() == Some("--updated");
    let shot = shot::Shot::from_arguments(std::env::args().skip(1 + usize::from(updated)))?;
    if !updated && let Some(root) = std::env::current_exe()?.parent() {
        updater::transaction::recover(root)?;
    }
    if let Some(profile) = profile() {
        return restart(&profile, shot.is_some());
    }
    let Some(paths) = paths::Paths::find() else { anyhow::bail!("this system has no folder for settings") };
    let settings = config::read(&paths.launcher).unwrap_or_default();
    i18n::set(choices::Own::language_from(&settings).unwrap_or_else(i18n::Language::system));
    let window = ViewportBuilder::default()
        .with_title(i18n::t!("window-title"))
        .with_icon(ui::art::icon())
        .with_decorations(false)
        .with_min_inner_size(vec2(1080.0, 680.0))
        .with_inner_size(vec2(1320.0, 760.0));
    let (window, centered) = match &shot {
        Some(shot) => (shot.window(window), false),
        None => (window, true),
    };
    let options = eframe::NativeOptions { viewport: window, centered, ..Default::default() };
    let run = eframe::run_native(
        "nfsmw-launcher",
        options,
        Box::new(move |created| {
            let app = app::App::new(&created.egui_ctx, paths, shot, &settings);
            if updated {
                updater::transaction::ready(&app.paths.build)?;
            }
            Ok(Box::new(app))
        }),
    );
    run.map_err(|error| anyhow::anyhow!("the window did not open: {error}"))
}

/// Moves the player's files to another folder, for the launcher and the game alike.
const PROFILE: &str = "BLACKBOX_PROFILE_DIR";

/// The profile folder this build comes with, while nothing else says where it is.
fn profile() -> Option<std::path::PathBuf> {
    if std::env::var_os(PROFILE).is_some() {
        return None;
    }
    updates::Build::read(std::env::current_exe().ok()?.parent()?).profile_dir
}

/// Start again with `profile` in the surroundings, where every part of the launcher and the game looks for it.
fn restart(profile: &std::path::Path, wait: bool) -> anyhow::Result<()> {
    let mut again = Command::new(std::env::current_exe()?);
    again.args(std::env::args_os().skip(1)).env(PROFILE, profile);
    let mut child = play::without_terminal(&mut again).spawn()?;
    if wait {
        anyhow::ensure!(child.wait()?.success(), "the picture was not taken");
    }
    Ok(())
}
