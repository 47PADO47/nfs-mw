//! The movie stage of the flow: what a movie hands back when it is over, and the screen or command it leads to. Skipped
//! without `NFSMW_GAME_DIR`: a front end starts the track-board loaders, which keep their first result for the process,
//! so a front end over an empty folder would leave the other tests an empty board.

use std::sync::Arc;

use game_install::GameDir;

use super::flow::flow_movie::AfterMovie;
use super::flow::{Frontend, Stage, Start};
use super::ids::screen::{MAIN_MENU_SUB, SAFE_HOUSE_RIVAL_BIO};
use super::logic::{Args, Command, Env};
use super::screens::Screens;
use crate::app::{Host, test_backend::NullBackend};
use crate::settings::{Partial, Settings, test_caps};
use crate::ui::{Catalog, SCREEN_FILES, UiAssets};

/// A scene with nothing in it: the window's scene while the front end runs.
struct Still;

impl crate::viewer::Scene for Still {
    fn title(&self) -> String {
        String::new()
    }
    fn init(&mut self, _: &mut dyn blackbox_gfx::RenderBackend) -> anyhow::Result<()> {
        Ok(())
    }
    fn update(&mut self, _: &mut dyn blackbox_gfx::RenderBackend, _: &crate::input::ActionState, _: f32) {}
    fn frame(&mut self, _: f32) -> (blackbox_gfx::FrameParams, &[blackbox_gfx::Instance]) {
        unreachable!()
    }
}

/// The front end over `dir`, the settings it reads and a host with a renderer that draws nothing.
pub(super) struct Rig {
    pub(super) fe: Frontend,
    host: Host,
    settings: Settings,
    changed: Partial,
}

impl Rig {
    fn new(dir: GameDir, assets: UiAssets, start: Start) -> Self {
        let settings = Settings::from(Partial::default());
        let catalog = Catalog::load(&dir, &SCREEN_FILES);
        let fe = Frontend::new(Screens::new(catalog, Arc::new(assets)), dir, start, None);
        let mut host = Host::new(Box::new(Still), &settings, None);
        host.renderer = Some(Box::new(NullBackend::new(test_caps::native())));
        Self { fe, host, settings, changed: Partial::default() }
    }

    /// Runs `f` with the front end, the host and the environment the plugin gives them.
    pub(super) fn with<R>(&mut self, f: impl FnOnce(&mut Frontend, &mut Host, &mut Env) -> R) -> R {
        let mut env =
            Env { settings: &mut self.settings, changed: &mut self.changed, caps: test_caps::native(), mods: None };
        f(&mut self.fe, &mut self.host, &mut env)
    }
}

/// A front end over the install, or `None` without `NFSMW_GAME_DIR`.
pub(super) fn install_rig() -> Option<Rig> {
    let root = std::env::var_os("NFSMW_GAME_DIR")?;
    let dir = GameDir::open(std::path::PathBuf::from(root)).unwrap();
    let assets = UiAssets::load(&dir).unwrap();
    Some(Rig::new(dir, assets, Start::Drive))
}

#[test]
fn a_movie_that_does_not_open_leaves_the_flow_where_it_was() {
    let Some(mut rig) = install_rig() else { return };
    rig.with(|fe, host, _| {
        fe.play_movie("no_such_movie", AfterMovie::Open(SAFE_HOUSE_RIVAL_BIO.to_owned(), Args::default()), host)
    });
    assert_eq!(rig.fe.stage, Stage::Menus, "no movie in the folder: nothing is played");
}

#[test]
fn a_movie_hands_the_flow_its_command_when_it_is_over() {
    let Some(mut rig) = install_rig() else { return };
    rig.fe.stage = Stage::Movie { then: AfterMovie::Command(Box::new(Command::QuitGame)) };
    rig.with(|fe, host, env| fe.end_movie(host, env));
    assert!(rig.fe.quit, "the command the movie was given runs");
    assert_eq!(rig.fe.stage, Stage::Menus);
}

#[test]
fn ending_when_no_movie_plays_changes_nothing() {
    let Some(mut rig) = install_rig() else { return };
    rig.fe.stage = Stage::Paused;
    rig.with(|fe, host, env| fe.end_movie(host, env));
    assert_eq!(rig.fe.stage, Stage::Paused, "only a movie's stage ends as a movie");
    assert!(!rig.fe.quit);
}

#[test]
fn a_story_movie_opens_its_screen_when_it_is_over() {
    let Some(mut rig) = install_rig() else { return };
    let command = Command::PlayMovie {
        movie: "storyfmv_saf25".to_owned(),
        then: AfterMovie::Open(SAFE_HOUSE_RIVAL_BIO.to_owned(), Args::default()),
    };
    rig.with(|fe, host, env| fe.apply(vec![command], host, env));
    assert!(matches!(rig.fe.stage, Stage::Movie { .. }), "the movie plays: {:?}", rig.fe.stage);
    assert_eq!(rig.fe.screens.top(), None, "no screen is up while the movie plays");
    rig.with(|fe, host, env| fe.end_movie(host, env));
    assert_eq!(rig.fe.stage, Stage::Menus);
    assert_eq!(rig.fe.screens.top(), Some(SAFE_HOUSE_RIVAL_BIO), "the story screen opens after the movie");
}

#[test]
fn a_tutorial_returns_to_the_screen_that_asked_for_it() {
    let Some(mut rig) = install_rig() else { return };
    let command = Command::PlayTutorial {
        movie: "drag_tutorial".to_owned(),
        back: MAIN_MENU_SUB.to_owned(),
        args: Args::default(),
    };
    rig.with(|fe, host, env| fe.apply(vec![command], host, env));
    assert!(matches!(rig.fe.stage, Stage::Movie { .. }), "the tutorial plays: {:?}", rig.fe.stage);
    rig.with(|fe, host, env| fe.end_movie(host, env));
    assert_eq!(rig.fe.screens.top(), Some(MAIN_MENU_SUB), "the screen that asked opens again");
}

/// A front-end movie skipped at 2 s: the flow puts the menu back, and the movie's sound goes with the movie's scene.
#[test]
fn a_skipped_front_end_movie_leaves_no_sound() {
    let Some(mut rig) = install_rig() else { return };
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let mut audio = crate::audio::Audio::replay(dir, 48_000);
    let command = Command::PlayMovie {
        movie: "storyfmv_saf25".to_owned(),
        then: AfterMovie::Open(SAFE_HOUSE_RIVAL_BIO.to_owned(), Args::default()),
    };
    rig.with(|fe, host, env| fe.apply(vec![command], host, env));
    let actions = crate::input::ActionState::default();
    let opening = std::time::Instant::now();
    let mut heard_for = 0.0;
    while heard_for < 2.0 {
        let host = &mut rig.host;
        host.scene.update(host.renderer.as_mut().unwrap().as_mut(), &actions, 1.0 / 60.0);
        audio.follow_scene_change(host.scene_changes);
        audio.follow_clip(host.scene.as_mut());
        audio.render_replay(800);
        if audio.active_streams().iter().any(|s| s == "movie") {
            heard_for += 1.0 / 60.0;
        }
        assert!(opening.elapsed().as_secs() < 60, "the movie's sound never started");
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
    // What the movie stage does on Accept, Start, Back or a click.
    rig.with(|fe, host, env| fe.end_movie(host, env));
    for _ in 0..30 {
        audio.follow_scene_change(rig.host.scene_changes);
        audio.follow_clip(rig.host.scene.as_mut());
        audio.render_replay(800);
    }
    assert!(audio.active_streams().is_empty(), "left playing: {:?}", audio.active_streams());
}

#[test]
fn direct_menu_start_keeps_the_hero_ride_through_new_career() {
    use super::ids::screen;
    use super::logic::Sub;
    use super::look::{CarLook, Look};
    use blackbox_feng::runtime::pad;

    let Some(root) = std::env::var_os("NFSMW_GAME_DIR") else { return };
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    crate::career::CareerHandle::shared().clear();
    let dir = GameDir::open(root).unwrap();
    let assets = UiAssets::load(&dir).unwrap();
    let mut rig = Rig::new(dir, assets, Start::Menu);
    rig.with(|fe, host, env| {
        env.settings.boot_to_menu = true;
        fe.begin(host, env);
        let mut step = |press, name, look| {
            for frame in 0..150 {
                let commands = fe.screens.update(1.0 / 60.0, if frame == 0 { press } else { 0 }, env);
                fe.apply(commands, host, env);
                fe.sync_backdrop(host);
            }
            assert_eq!(fe.screens.top(), Some(name));
            assert_eq!(fe.look, look, "{name}");
        };
        step(0, screen::MAIN_MENU, Look::Main);
        step(pad::ACCEPT, MAIN_MENU_SUB, Look::Car(CarLook::career_start()));
        step(pad::ACCEPT, screen::DIALOG, Look::Car(CarLook::career_start()));
        for sub in [Sub::Options, Sub::QuickRace, Sub::CustomRace] {
            fe.show_menu_at(MAIN_MENU_SUB, Args { sub, ..Default::default() }, host, env);
            assert_eq!(fe.look, Look::Main, "{sub:?}");
        }
        fe.show_menu_at(screen::MC_PROFILE_MANAGER, Args::default(), host, env);
        assert_eq!(fe.look, Look::Main);
    });
}

#[test]
fn returning_to_main_retains_the_current_career_ride_only_for_its_profile() {
    use super::logic::Sub;
    use super::look::{CarLook, Look};
    use crate::career::{Career, CareerData, CareerHandle};
    let Some(mut rig) = install_rig() else { return };
    let _guard = crate::career::SHARED_CAREER_TEST.lock().unwrap_or_else(|e| e.into_inner());
    let data = CareerData::cached(&rig.fe.dir).unwrap();
    let mut career = Career::new("return", data, &Default::default()).unwrap();
    let punto = career.data.cars.iter().find(|c| c.name.eq_ignore_ascii_case("punto")).unwrap();
    career.stable.cars[0] = nfsmw_career::stable::CarRecord {
        handle: 7,
        frontend_key: punto.frontend_key,
        vehicle_key: punto.vehicle_key,
        flags: nfsmw_career::stable::CarRecord::FLAG_OWNED,
        ..nfsmw_career::stable::CarRecord::free()
    };
    career.settings.car_handle = 7;
    rig.fe.career = CareerHandle::shared();
    rig.fe.career.load(career);
    rig.with(|fe, host, env| {
        let punto = Look::Car(CarLook::of_profile(&fe.career));
        fe.show_menu(host, env);
        assert_eq!(fe.look, Look::Main);
        fe.show_menu_at(MAIN_MENU_SUB, Args { sub: Sub::Career, ..Default::default() }, host, env);
        assert_eq!(fe.look, punto);
        fe.show_menu(host, env);
        assert_eq!(fe.look, punto);
        fe.career.clear();
        fe.sync_backdrop(host);
        assert_eq!(fe.look, Look::Main);
    });
}
