//! Command dispatch.

mod dump_anim;
mod install;
#[cfg(feature = "multiplayer")]
mod net;
mod setup;
mod start;
mod view_parts;

use anyhow::Result;
use nfsmw_data::game::open_install;

use crate::cli::{Cli, Command};
use crate::input::Bindings;
use crate::scenes::{car::CarScene, world::WorldScene};
use crate::settings::{Partial, Settings};

/// The LAN switches the game starts with (`--host`, `--connect`); nothing without multiplayer.
#[cfg(feature = "multiplayer")]
type NetLaunch = crate::cli::NetArgs;
#[cfg(not(feature = "multiplayer"))]
#[derive(Default)]
struct NetLaunch;

/// Runs the window with the front end on top of an empty backdrop. `settings` are the ones the caller loaded, so a
/// command loads them once.
#[allow(clippy::too_many_arguments)]
fn run_front_end(
    dir: &game_install::GameDir,
    settings: &Settings,
    mods: crate::modding::Mods,
    (start, launch): (crate::frontend::Start, &NetLaunch),
    script: Option<&str>,
    look: Option<crate::frontend::Look>,
    view: &crate::cli::ViewArgs,
    settled: bool,
) -> Result<()> {
    let script = script.map(crate::frontend::UiScript::parse).transpose().map_err(anyhow::Error::msg)?;
    let mut options = view.run_options(dir, true).with_mods(mods);
    #[cfg(feature = "multiplayer")]
    {
        options.net = Some(net::plugin(dir, launch, settings));
    }
    #[cfg(not(feature = "multiplayer"))]
    let _ = launch;
    // The picture of a screen (`view-screen --screenshot`) shows the camera where its intro ends.
    let camera = match settled {
        true => crate::frontend::CameraRig::settled(),
        false => crate::frontend::CameraRig::default(),
    };
    options.frontend = Some(crate::frontend::FrontendPlugin {
        dir: dir.clone(),
        start,
        script,
        browse: None,
        career: crate::career::CareerHandle::shared(),
        look: look.clone(),
        camera: camera.clone(),
    });
    crate::app::run(
        Box::new(crate::frontend::MenuScene::with_look(Some(dir.clone()), look.unwrap_or_default()).with_rig(camera)),
        settings,
        options,
    )
}

// The estimate counts every local of this start-up function once; it runs once, on the main thread, and does not recurse.
#[allow(unknown_lints, clippy::large_unopt_stack_frames)]
pub fn run(cli: Cli) -> Result<()> {
    let game_dir = cli.game_dir.as_deref();
    #[cfg(feature = "multiplayer")]
    if let Some(result) = net::run_without_window(&cli.net, game_dir) {
        return result;
    }
    #[cfg(feature = "multiplayer")]
    let launch = cli.net.clone();
    #[cfg(not(feature = "multiplayer"))]
    let launch = NetLaunch;
    // No command at all: the game, as `play` starts it.
    let command = cli.command.unwrap_or_else(Command::play);
    // The seed and the stock rules are set before the settings, the mods or any random source is read.
    if let Some(view) = command.view_args() {
        crate::parity::init(view.parity_options());
        // The mods and a world may be read before there is a renderer to ask, which then has its say.
        crate::scenes::world::texture_stream::set_enabled(true);
        if let Some(dir) = game_install::cache_dir(&nfsmw_data::game::SPEC) {
            crate::modding::content::replace::prepared::keep_in(dir.join("pictures"));
        }
    }
    if let Some(race_run) = command.race_run() {
        crate::parity::race_run::init(race_run.options(|name| std::env::var(name).ok()));
    }
    if let Command::ViewWorld { skip_cinematics: true, .. } = &command {
        crate::parity::career_trace::set_run_options(false, true, false);
    }
    if let Command::Play { career_run, .. } = &command {
        let path =
            crate::parity::career_trace::path_of(career_run.career_trace.clone(), |name| std::env::var(name).ok());
        crate::parity::career_trace::init(path.as_deref());
        crate::parity::career_trace::set_exit_after_first_car(career_run.exit_after_first_car);
        let first_lot = career_run.career_start == crate::cli::career_args::CareerStart::FirstCarLot;
        crate::parity::career_trace::set_run_options(
            career_run.exit_after_first_visit,
            career_run.skip_cinematics,
            first_lot,
        );
        crate::parity::nis_capture::init_from_env();
    }
    match command {
        Command::CheckInstall => install::check(game_dir),
        Command::Setup => setup::run(game_dir),
        Command::Keys => {
            let s = Settings::load(Partial::default());
            print!("{}", Bindings::load(&s).describe());
            Ok(())
        }
        Command::ListCars => {
            for car in nfsmw_data::car::list(&open_install(game_dir)?) {
                println!("{car}");
            }
            Ok(())
        }
        Command::ListAssets => {
            let dir = open_install(game_dir)?;
            let assets = nfsmw_data::world::SharedAssets::load(&dir, nfsmw_data::world::DEFAULT_TRACK)?;
            for name in assets.names() {
                println!("{name}");
            }
            Ok(())
        }
        Command::ListMovies => {
            for movie in crate::movie::list(&open_install(game_dir)?) {
                println!("{movie}");
            }
            Ok(())
        }
        Command::ListScreens => {
            let catalog = crate::ui::Catalog::load(&open_install(game_dir)?, &crate::ui::SCREEN_FILES);
            print!("{}", crate::frontend::dump::list(&catalog));
            Ok(())
        }
        Command::Strings { filter, match_catalog } => {
            let dir = open_install(game_dir)?;
            let data = nfsmw_data::shared::language(&dir)?;
            let table = blackbox_text::StringTable::from_file(&data)?;
            if match_catalog {
                let names = nfsmw_data::languages::table(&dir, "LANGUAGES/Labels.bin").ok();
                print!("{}", crate::i18n::matching::report(&table, names.as_ref()));
                return Ok(());
            }
            print!("{}", crate::frontend::dump::strings(&table, filter.as_deref().unwrap_or_default()));
            Ok(())
        }
        Command::DumpScreen { name } => {
            let catalog = crate::ui::Catalog::load(&open_install(game_dir)?, &crate::ui::SCREEN_FILES);
            let package =
                catalog.find(&name).ok_or_else(|| anyhow::anyhow!("no screen {name:?} (try list-screens)"))?;
            print!("{}", crate::frontend::dump::dump(package));
            Ok(())
        }
        Command::DumpAnim { path, bank, sample } => dump_anim::run(game_dir, &path, bank.as_deref(), sample),
        Command::NisReport { scene, event } => {
            let dir = open_install(game_dir)?;
            let json = crate::scenes::world::nis_report_json(&dir, scene.as_deref(), event.as_deref());
            println!("{}", json.map_err(anyhow::Error::msg)?);
            Ok(())
        }
        Command::ViewAnim { path, skeleton, clip, time, view } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let scene =
                crate::scenes::anim_view::AnimViewScene::open(&dir, &path, skeleton.as_deref(), clip.as_deref(), time)?;
            let run_options = view.run_options(&dir, false).with_mods(mods);
            crate::app::run(Box::new(scene), &Settings::load(view.settings_layer()), run_options)
        }
        Command::Play { skip_boot, drive, aliases, ui_script, boot_flow, career_run, view, .. } => {
            // Before the install and the mods are read: that takes seconds, and the shaders of a new version far more.
            let hidden = view.screenshot.is_some() || view.offscreen || view.bench_seconds.is_some();
            crate::app::start_screen::open(&Settings::load(view.settings_layer()), hidden);
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let settings = Settings::load(view.settings_layer());
            let scripted = skip_boot || ((ui_script.is_some() || settings.boot_to_menu) && !boot_flow);
            let start = match career_run.new_career {
                Some(alias) => crate::frontend::Start::NewCareer(alias),
                None => start::of(drive || session_starts(&launch), aliases, scripted, settings.skip_intro),
            };
            run_front_end(&dir, &settings, mods, (start, &launch), ui_script.as_deref(), None, &view, false)
        }
        Command::ViewScreen {
            name,
            pause,
            options,
            safehouse,
            sequence,
            sms,
            category,
            ui_script,
            look,
            car,
            view,
        } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let category = match category.to_ascii_lowercase().as_str() {
                "audio" => crate::frontend::Category::Audio,
                "video" => crate::frontend::Category::Video,
                "video-advanced" => crate::frontend::Category::VideoAdvanced,
                "gameplay" => crate::frontend::Category::Gameplay,
                "player" => crate::frontend::Category::Player,
                "hud" => crate::frontend::Category::Hud,
                "controls" => crate::frontend::Category::Controls,
                "discord" => crate::frontend::Category::Discord,
                "mods" => crate::frontend::Category::Mods,
                other => {
                    anyhow::bail!(
                        "unknown category {other:?} (audio, video, video-advanced, gameplay, player, hud, controls, discord, mods)"
                    )
                }
            };
            if crate::ui::Catalog::load(&dir, &crate::ui::SCREEN_FILES).find(&name).is_none() {
                anyhow::bail!("no screen {name:?} in the install (try list-screens)");
            }
            if safehouse || !sms.is_empty() {
                let data = std::sync::Arc::new(crate::career::CareerData::load(&dir)?);
                let mut career = crate::career::Career::new("PREVIEW", data, &Default::default())?;
                for id in &sms {
                    anyhow::ensure!(career.settings.sms.deliver(*id), "there is no text message {id}");
                }
                if safehouse {
                    crate::frontend::preview::prepare(&name, &mut career);
                }
                crate::career::CareerHandle::shared().set(career);
            }
            let start = crate::frontend::Start::Screen(
                name,
                crate::frontend::Args { pause, options, safehouse, sequence, category, ..Default::default() },
            );
            let settle = view.screenshot.is_some().then_some("wait 2");
            let look = look.map(|kind| crate::frontend::Look::from_cli(&kind, car.as_deref())).transpose()?;
            let settings = Settings::load(view.settings_layer());
            let settled = view.screenshot.is_some();
            run_front_end(
                &dir,
                &settings,
                mods,
                (start, &launch),
                ui_script.as_deref().or(settle),
                look,
                &view,
                settled,
            )
        }
        Command::FengViewer { name, view } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let scene = crate::scenes::feng::FengViewerScene::open(&dir, name.as_deref())?;
            let start = crate::frontend::Start::Browse(scene.start_name().to_owned());
            // A screenshot waits for the screen to settle, as view-screen's does.
            let settle = view.screenshot.is_some().then_some("wait 2");
            let script = settle.map(crate::frontend::UiScript::parse).transpose().map_err(anyhow::Error::msg)?;
            let plugin = crate::frontend::FrontendPlugin {
                dir: dir.clone(),
                start,
                script,
                browse: Some(scene.browse()),
                career: crate::career::CareerHandle::shared(),
                look: None,
                camera: Default::default(),
            };
            let mut options = view.run_options(&dir, true).with_mods(mods);
            options.frontend = Some(plugin);
            crate::app::run(Box::new(scene), &Settings::load(view.settings_layer()), options)
        }
        Command::SoundViewer { bank, view } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let scene = crate::scenes::sounds::SoundsScene::open(&dir, bank.as_deref())?;
            let run_options = view.run_options(&dir, false).with_mods(mods);
            crate::app::run(Box::new(scene), &Settings::load(view.settings_layer()), run_options)
        }
        Command::PlayMovie { name, start, view } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let scene = crate::movie::MovieScene::open(&dir, &name, f64::from(start))?;
            let run_options = view.run_options(&dir, false).with_mods(mods);
            crate::app::run(Box::new(scene), &Settings::load(view.settings_layer()), run_options)
        }
        Command::ViewCar { car, lod, all_parts, preset, parts, yaw, zoom, pitch, focus_height, rider_state, view } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let options = nfsmw_data::car::LoadOptions { lod, all_parts, preset };
            let rider_state = rider_state.as_deref().map(crate::scenes::world::drive::rider::parse_state);
            let rider_state = rider_state.transpose().map_err(|error| anyhow::anyhow!("--rider-state: {error}"))?;
            let selection = view_parts::selection(&dir, &car, &parts)?;
            let model = nfsmw_data::car::load_customized(&dir, &car, &options, &selection)?;
            let run_options = view.run_options(&dir, false).with_mods(mods);
            crate::app::run(
                Box::new(
                    CarScene::new(model, yaw)
                        .with_customization(selection)
                        .with_view(zoom, pitch, focus_height)
                        .with_rider_state(rider_state)
                        .with_source(dir, options),
                ),
                &Settings::load(view.settings_layer()),
                run_options,
            )
        }
        Command::AssetViewer { car, view } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let scene = crate::scenes::assets::AssetScene::open_cars(&dir, &car)?;
            let run_options = view.run_options(&dir, false).with_mods(mods);
            crate::app::run(Box::new(scene), &Settings::load(view.settings_layer()), run_options)
        }
        Command::ViewAssets { name, view } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let scene = crate::scenes::assets::AssetScene::open_scenery(&dir, name.as_deref())?;
            let run_options = view.run_options(&dir, false).with_mods(mods);
            crate::app::run(Box::new(scene), &Settings::load(view.settings_layer()), run_options)
        }
        Command::ViewWorld {
            at,
            height,
            heading,
            pitch,
            fog_distance,
            wait_for_load,
            drive,
            drive_script,
            view,
            ..
        } => {
            let (dir, mods) = crate::modding::open_install(game_dir, &view)?;
            let driving = drive.is_some();
            let drive = drive.map(|car| crate::scenes::world::DriveOptions { car, script: drive_script });
            let options =
                crate::scenes::world::Options { at, height, heading, pitch, fog_distance, wait_for_load, drive };
            let settings = Settings::load(view.settings_layer());
            let world = crate::modding::content::worlds::chosen(settings.world.as_ref().map(|id| id.as_str()))?;
            crate::app::run(
                Box::new(WorldScene::open_in(&dir, options, world)?),
                &settings,
                view.run_options(&dir, driving).with_mods(mods),
            )
        }
    }
}

/// `--host` and `--connect` go straight into free roam, where the session's world runs.
#[cfg(feature = "multiplayer")]
fn session_starts(launch: &NetLaunch) -> bool {
    launch.starts_session()
}

#[cfg(not(feature = "multiplayer"))]
fn session_starts(_launch: &NetLaunch) -> bool {
    false
}
