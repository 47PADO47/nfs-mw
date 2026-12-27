//! Starting free roam behind a loading screen (docs/specs/loading-screen.md). The screen is up at once: the world is
//! built on a thread (the install's tables, the physics, the car, the streaming index take seconds) while the screen
//! animates, then it is put in the window concealed and streams until it reports ready, and the front end reveals it.

use std::thread::JoinHandle;

use anyhow::Result;

use super::*;
use crate::scenes::world::{DriveOptions, Options, StartCars, WorldLoad, WorldScene};
use crate::viewer::Scene;

/// How free roam starts: the stock car on the start of the track, and the world waits for its load so the
/// loading screen covers it (`wait_for_load`).
pub(in crate::frontend) fn free_roam_options(car: &str) -> Options {
    Options {
        at: None,
        height: 40.0,
        heading: 45.0,
        pitch: -20.0,
        fog_distance: 3000.0,
        wait_for_load: true,
        drive: Some(DriveOptions { car: car.to_owned(), script: None }),
    }
}

/// The loading screen a start shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LoadingScreen {
    /// `WS_Loading.fng`: free roam and Quick Race.
    Plain,
    /// `Loading_Tips.fng`: the career, with a tip and its picture.
    Tips,
}

impl LoadingScreen {
    pub(super) fn file(self) -> &'static str {
        match self {
            Self::Plain => LOADING,
            Self::Tips => LOADING_TIPS,
        }
    }
}

/// Where the world starts when it replaces the safe house menu that stood before it (Resume Career, the first visit): at the
/// marker of the last safe house the player came to, else at the career's start point. The zone is not kept across runs.
#[derive(Default)]
pub(super) struct SafeHouseStart {
    /// The last safe house zone the player came to in this run.
    pub(super) zone: Option<String>,
    /// The next world starts there (`start_from_safe_house`).
    pub(super) pending: bool,
    /// One exit from a lot entered while driving. The last safe house stays available for later starts.
    pub(super) lot: Option<String>,
}

impl SafeHouseStart {
    /// The prologue opens the lot directly. With no visited zone, the world uses the career start marker.
    pub(super) fn first_drive() -> Self {
        Self { pending: true, ..Self::default() }
    }

    /// The zone the next world starts at: a car lot just left, else the last safe house.
    pub(super) fn start_zone(&mut self) -> Option<String> {
        self.lot.take().or_else(|| self.zone.clone())
    }
}

/// Where a start is. The state is the front end's; the world is the scene's.
pub(super) enum Load {
    /// The world is being built on a thread.
    Building(JoinHandle<Result<WorldLoad>>),
    /// The world is built and waits in [`Host::built_world`]. Each step from here has a frame of its own, so that the
    /// loading screen keeps moving.
    Built,
    /// The world is in the window and has not run yet.
    Installed,
    /// The world is in the window, concealed, and streaming.
    Streaming,
}

impl Frontend {
    /// Starts free roam behind `screen`: the screen opens now, the world is built on a thread and is not shown or heard
    /// until it reports ready (`loading_frame`).
    pub(super) fn start_free_roam(&mut self, screen: LoadingScreen, host: &mut Host, env: &mut Env) {
        self.latch = true;
        self.screens.clear();
        log::info!("starting free roam");
        let dir = self.dir.clone();
        let car = self.quick_car.take().unwrap_or_else(crate::frontend::look::CarLook::default_drive);
        let handoff = serde_json::json!({"to": "world", "car": car, "race": self.quick_race,
            "career": self.career.is_active(), "drive_to_safe_house": self.drive_to_safe_house,
            "safe_house_start": self.safe_house_start.pending});
        crate::parity::career_trace::record("world_load", handoff);
        let world = self.second_world(env);
        let race = self.quick_race.clone().filter(|_| self.race_options.as_ref().is_some_and(|options| options.career));
        let start = StartCars { career: self.career.clone(), profiles: self.profiles.clone(), race };
        let spawned = std::thread::Builder::new().name("world-load".to_owned()).spawn(move || {
            WorldScene::load_in(&dir, free_roam_options(&car), world).map(|load| load.with_cars(&dir, &car, &start))
        });
        let world = match spawned {
            Ok(world) => world,
            Err(e) => {
                log::error!("cannot start free roam: {e}");
                self.quick_custom = None;
                return;
            }
        };
        self.load = Some(Load::Building(world));
        self.stage = Stage::Loading;
        let commands = self.screens.open(screen.file(), Args::default(), true, env);
        self.apply(commands, host, env);
    }

    /// The second world the `world` setting names, for a plain Free Roam start; the city for every other start (the career,
    /// races and the rest are the city's). A name no mod provides is logged and the city is played.
    fn second_world(&mut self, env: &Env) -> Option<crate::modding::content::worlds::World> {
        if !std::mem::take(&mut self.free_roam_world) {
            return None;
        }
        let id = env.settings.world.as_ref().map(|id| id.as_str());
        crate::modding::content::worlds::chosen(id).unwrap_or_else(|error| {
            log::warn!("{error:#}; playing the city");
            None
        })
    }

    /// One frame of the loading stage: the screen animates, and the start goes on a step when its state allows. Nothing
    /// pauses or skips it, so the pad is not read.
    pub(in crate::frontend) fn loading_frame(&mut self, dt: f32, host: &mut Host, env: &mut Env) {
        let _trace = blackbox_trace::scope("Loading screen");
        let commands = self.screens.update(dt, 0, env);
        self.apply(commands, host, env);
        let Some(load) = self.load.take() else { return self.reveal() };
        match load {
            Load::Building(world) => {
                if !world.is_finished() {
                    self.load = Some(Load::Building(world));
                    return;
                }
                self.world_built(world, host, env);
            }
            Load::Built => self.install_world(host, env),
            Load::Installed => {
                self.paused.set(false);
                self.load = Some(Load::Streaming);
            }
            Load::Streaming => {
                // A race asked for is part of the start: the screen stays up until the car stands on its grid.
                // Asked in every frame: it hurries the shaders along while the scene still loads.
                let drawable = host.renderer.as_mut().is_none_or(|renderer| renderer.pipelines_ready());
                if !loading::start_over(host.scene.ready() && drawable, host.scene.race_staging()) {
                    self.load = Some(Load::Streaming);
                    return;
                }
                self.reveal();
            }
        }
    }

    /// The world is built, and gets what the player chose. A world that could not be built takes the player back to the
    /// main menu.
    fn world_built(&mut self, world: JoinHandle<Result<WorldLoad>>, host: &mut Host, env: &mut Env) {
        let mut world = match world.join() {
            Ok(Ok(load)) => load.build(),
            Ok(Err(e)) => return self.loading_failed(&format!("{e:#}"), host, env),
            Err(_) => return self.loading_failed("the loading thread panicked", host, env),
        };
        world.set_career(self.career.clone(), self.profiles.clone());
        if self.career.is_active()
            && let Some(clock) = self.parked_career_clock.clone().or_else(|| host.scene.career_clock())
        {
            world.restore_career_clock(clock);
        }
        if let Some(setup) = self.split.as_ref()
            && setup.customs[1]
        {
            world.set_car_shading(env.settings.effective_car_shading());
            let result = host
                .renderer
                .as_mut()
                .ok_or_else(|| anyhow::anyhow!("Renderer is not ready"))
                .and_then(|renderer| world.prepare_custom_split(renderer.as_mut(), setup));
            if let Err(error) = result {
                return self.loading_failed(&format!("Player 2 My Cars setup: {error:#}"), host, env);
            }
        }
        if let Some(setup) = self.coop.as_ref().map(|session| session.setup.clone()) {
            world.queue_coop(setup);
        }
        if let Some(race) = self.quick_race.take() {
            // The challenge series, Quick Play and a custom race set their options; a race started by hand runs as the data has it.
            let mut options = self.race_options.take().unwrap_or_default();
            options.from_menu = true;
            match self.split.clone() {
                Some(setup) => world.queue_split_race(race, options, setup),
                None => world.queue_race(race, options),
            }
        }
        if std::mem::take(&mut self.safe_house_start.pending) {
            let zone = self.safe_house_start.start_zone();
            world.start_at_safe_house(zone.as_deref(), self.safe_house_start.zone.as_deref());
        }
        if let Some(point) = self.jump_start.take() {
            world.start_at_point(point);
        }
        if std::mem::take(&mut self.drive_to_safe_house) {
            world.start_drive_to_safe_house();
        }
        host.built_world = Some(Box::new(world));
        self.load = Some(Load::Built);
    }

    /// Puts the world in the window, concealed, to stream from the next frame on.
    fn install_world(&mut self, host: &mut Host, env: &mut Env) {
        let Some(world) = host.built_world.take() else {
            return self.loading_failed("the built world is gone", host, env);
        };
        self.paused.set(true);
        self.conceal.set(true);
        let scene = Pausable::new(world, self.paused.clone()).with_conceal(self.conceal.clone());
        // The menu backdrop is parked, not freed: the menus that come back after the race reuse it.
        if !self.replace_scene(host, Box::new(scene), true) {
            return self.loading_failed("the world could not be put in the window", host, env);
        }
        self.parked_career_clock = None;
        if let Some(id) = self.quick_custom.take()
            && let Err(error) = self.apply_my_car(host, &id)
        {
            return self.loading_failed(&format!("My Cars setup: {error:#}"), host, env);
        }
        self.load = Some(Load::Installed);
    }

    fn loading_failed(&mut self, reason: &str, host: &mut Host, env: &mut Env) {
        log::error!("cannot start free roam: {reason}");
        crate::parity::career_trace::record("world_load_failed", serde_json::json!({"reason": reason}));
        self.load = None;
        self.paused.set(false);
        self.quick_custom = None;
        self.show_menu(host, env);
    }

    /// Loading is over: the world is shown and the stage goes on to driving.
    fn reveal(&mut self) {
        loading::step(&self.conceal, true);
        self.latch = true;
        self.screens.clear();
        self.stage = Stage::Playing;
        log::info!("loaded: free roam starts");
        crate::parity::career_trace::record("world_shown", serde_json::Value::Null);
    }
}
