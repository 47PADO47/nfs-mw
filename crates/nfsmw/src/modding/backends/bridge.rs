//! The per-frame context the mods' calls read and write.
//!
//! The ports in this folder read it and queue their writes in it, all on the main thread, inside a mod callback. The frame
//! systems in `plugin.rs` do the rest: [`Bridge::sync`] copies the scene's clock, car, camera and track in before the mods
//! run, [`Bridge::press`] fires the hotkeys that were pressed, and [`Bridge::apply`] makes the scene and the console take
//! what the mods asked for. Nothing here is a global: the bridge belongs to the `Mods` resource, and the ports hold an `Rc`
//! to it.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;

use bevy_input::keyboard::KeyCode;
use blackbox_attrib::Database;
use blackbox_modding::content::{
    GradingProfile, ModelSwapProfile, NitrousProfile, RainSplashProfile, SkidMarksProfile, SkyProfile, SparksProfile,
    TireSmokeProfile, WetRoadProfile, WindProfile, XenonProfile, parse_grading_profile, parse_model_swap_profile,
    parse_nitrous_profile, parse_rain_splash_profile, parse_skid_marks_profile, parse_sky_profile,
    parse_sparks_profile, parse_tire_smoke_profile, parse_wet_road_profile, parse_wind_profile, parse_xenon_profile,
};
use blackbox_modding::host::{HotkeyHandler, OptionsModel};
use blackbox_ui::ThemeId;
use game_install::{GameDir, LazySource};
use nfsmw_data::pursuit::{HeatRow, heat_row, race_heat_row};
use nfsmw_modding::abi::CopTable;

use super::commands::ModCommand;
use super::input::Hotkey;
use super::map::{self, ModBlip};
use super::menu_store::{ConfigFile, ValueStore};
use super::menus::MenuRow;
use super::settings::{self, OptionHandler};
use super::time::{self, Clock, ClockRequest};
use super::ui::UiRecord;
use super::variants::{
    COLLISION_SPARKS_KIND, CacheCell, GRADING_KIND, NITROUS_KIND, RAIN_SPLASH_KIND, SKID_MARKS_KIND, SKY_KIND,
    TIRE_SMOKE_KIND, TREES_KIND, WET_ROAD_KIND, WIND_KIND, XENON_SPARKS_KIND,
};
use super::world::{self, WorldRequest};
use crate::devtools::Console;
use crate::effect_variants::EffectVariants;
use crate::viewer::{CameraReadout, PlayerCar, Scene, WorldInfo};

pub struct Bridge {
    /// The last handle given out. Handles start at 1; 0 means none.
    last_handle: Cell<u64>,
    /// Console commands the mods registered, in registration order.
    pub(super) commands: RefCell<Vec<ModCommand>>,
    /// Console lines the mods asked to run (`bb.commands.run`), handed to the console by [`Bridge::apply`].
    pub(super) queued_lines: RefCell<Vec<String>>,
    /// Hotkeys the mods registered.
    pub(super) hotkeys: RefCell<Vec<Hotkey>>,
    /// The day clock as the mods see it this frame, or `None` when the scene has no clock (the menus).
    pub(super) clock: Cell<Option<Clock>>,
    /// Clock changes the mods asked for, applied to the scene in order by [`Bridge::apply`].
    pub(super) clock_requests: RefCell<Vec<ClockRequest>>,
    /// The player's car as the mods see it this frame, or `None` when no car is driven.
    pub(super) vehicle: Cell<Option<PlayerCar>>,
    /// The player's engine, pedals and car id as the mods see them this frame (`bb.engine`), or `None` when no car is driven.
    pub(super) engine: RefCell<Option<crate::engine_switch::EngineReadout>>,
    /// The mod that stopped the engine and has not started it again: the engine runs when that mod unloads.
    pub(super) engine_holder: RefCell<Option<String>>,
    /// The camera as the mods see it this frame, or `None` where the scene has none.
    pub(super) camera: Cell<Option<CameraReadout>>,
    /// The track and the district this frame, or `None` where no world is loaded.
    pub(super) world: RefCell<Option<WorldInfo>>,
    /// Changes to the car, the camera, the weather, the traffic and the HUD message the mods asked for, applied to the
    /// scene in order by [`Bridge::apply`].
    pub(super) world_requests: RefCell<Vec<WorldRequest>>,
    /// The tyre hook of a mod and the car's physical summary (`bb.handling`, `bb.vehicles` 1.3 `spec`).
    pub(super) handling: super::handling::HandlingState,
    /// The minimap blips the mods placed.
    pub(super) blips: RefCell<Vec<ModBlip>>,
    /// The rows the mods added to the Mods page of the options.
    pub(super) menu_rows: RefCell<Vec<MenuRow>>,
    /// The options of the gameplay settings: the game's own and what the mods added (`bb.settings`).
    pub(super) options: RefCell<OptionsModel>,
    /// The callbacks the mods gave for their options.
    pub(super) option_handlers: RefCell<Vec<OptionHandler>>,
    /// The chosen value of each option read so far, so the config file is not read every frame.
    pub(super) option_choices: RefCell<HashMap<String, String>>,
    /// The profile of the nitrous variant in effect, read from the install once per chosen value (`nitrous_profile`).
    pub(super) nitrous_cache: CacheCell<NitrousProfile>,
    /// The same for the tire smoke variant (`tire_smoke_profile`).
    pub(super) tire_smoke_cache: CacheCell<TireSmokeProfile>,
    /// The same for the collision spark variant (`collision_sparks_profile`) and the restored spark variant (`xenon_sparks_profile`).
    pub(super) collision_sparks_cache: CacheCell<SparksProfile>,
    pub(super) xenon_sparks_cache: CacheCell<XenonProfile>,
    /// The same for the wind variant (`wind_profile`).
    pub(super) wind_cache: CacheCell<WindProfile>,
    /// The same for the skid mark, rain splash and wet road variants.
    pub(super) skid_marks_cache: CacheCell<SkidMarksProfile>,
    pub(super) rain_splash_cache: CacheCell<RainSplashProfile>,
    pub(super) wet_road_cache: CacheCell<WetRoadProfile>,
    /// The same for the sky variant (`sky_profile`).
    pub(super) sky_cache: CacheCell<SkyProfile>,
    /// The same for the trees variant (`trees_profile`), and the profile whose models are in effect in the world's loaders
    /// (`publish_replacements`).
    pub(super) trees_cache: CacheCell<ModelSwapProfile>,
    pub(super) replace: RefCell<super::replace::ReplaceState>,
    /// The mods whose replacements are switched off (`park`).
    pub(super) parked: RefCell<BTreeSet<String>>,
    /// The same for the colour grading variant (`grading_profile`), and the look made from the profile last read, with its cubes
    /// (`grading_look`; `None` for a profile whose cubes did not read).
    pub(super) grading_cache: CacheCell<GradingProfile>,
    pub(super) grading_look_cache: RefCell<Option<super::grading::LookCache>>,
    /// The themes the mods registered (`bb.ui`), with the draw specs of their slots.
    pub(super) ui_themes: RefCell<Vec<UiRecord>>,
    /// The mod theme the player chose on the Mods page, or `None` for the built-in style (`ui.rs`). The theme sync
    /// reads it each frame and keeps it while the theme is registered.
    pub(super) ui_theme_choice: Cell<Option<ThemeId>>,
    /// Where the rows' values are saved.
    pub(super) store: Box<dyn ValueStore>,
    /// The install, once the layers are in place (see `open.rs`). The cop waves of the install are read through it.
    install: RefCell<Option<GameDir>>,
    /// The makers of lazy files that mods gave before the install was known: they join it in [`Bridge::set_install`].
    lazy_pending: RefCell<Vec<(String, Arc<dyn LazySource>)>>,
}

impl Default for Bridge {
    /// The bridge of a game run: the rows' values go to the config file.
    fn default() -> Self {
        Self::with_store(Box::new(ConfigFile))
    }
}

impl Bridge {
    /// A bridge whose rows save their values in `store`.
    pub fn with_store(store: Box<dyn ValueStore>) -> Self {
        Self {
            last_handle: Cell::new(0),
            commands: RefCell::default(),
            queued_lines: RefCell::default(),
            hotkeys: RefCell::default(),
            clock: Cell::new(None),
            clock_requests: RefCell::default(),
            vehicle: Cell::new(None),
            engine: RefCell::default(),
            engine_holder: RefCell::default(),
            camera: Cell::new(None),
            world: RefCell::default(),
            world_requests: RefCell::default(),
            handling: Default::default(),
            blips: RefCell::default(),
            menu_rows: RefCell::default(),
            options: RefCell::new(OptionsModel::new(settings::builtin())),
            option_handlers: RefCell::default(),
            option_choices: RefCell::default(),
            nitrous_cache: RefCell::default(),
            tire_smoke_cache: RefCell::default(),
            collision_sparks_cache: RefCell::default(),
            xenon_sparks_cache: RefCell::default(),
            wind_cache: RefCell::default(),
            skid_marks_cache: RefCell::default(),
            rain_splash_cache: RefCell::default(),
            wet_road_cache: RefCell::default(),
            sky_cache: RefCell::default(),
            trees_cache: RefCell::default(),
            replace: RefCell::default(),
            parked: RefCell::default(),
            grading_cache: RefCell::default(),
            grading_look_cache: RefCell::default(),
            ui_themes: RefCell::default(),
            ui_theme_choice: Cell::new(None),
            store,
            install: RefCell::default(),
            lazy_pending: RefCell::default(),
        }
    }

    /// A handle nobody has been given yet.
    pub(super) fn next_handle(&self) -> u64 {
        let handle = self.last_handle.get() + 1;
        self.last_handle.set(handle);
        handle
    }

    /// Give the bridge the install, with its layers in place. The cop waves read the install's attributes through it.
    pub fn set_install(&self, dir: GameDir) {
        for (owner, source) in self.lazy_pending.take() {
            dir.add_lazy_source(&owner, source);
        }
        *self.install.borrow_mut() = Some(dir);
    }

    /// The mod `owner` makes some of its files when they are read (`bb.content`, `provide_lazy_files`): `source` is asked for
    /// them. A mod loads before the install is known, so the maker waits here until [`Bridge::set_install`]; after that it
    /// goes straight to the install, whose clones share it.
    pub(super) fn add_lazy_source(&self, owner: &str, source: Arc<dyn LazySource>) {
        if let Some(install) = self.install.borrow().as_ref() {
            install.add_lazy_source(owner, source);
            return;
        }
        self.lazy_pending.borrow_mut().push((owner.to_owned(), source));
    }

    /// A copy of the install, with its layers (late ones included: they are shared by every copy). `None` until known.
    pub(in crate::modding) fn install(&self) -> Option<GameDir> {
        self.install.borrow().clone()
    }

    /// The install's wave of `table` at `level`, as the install defines it. `NotReady` until the install is known,
    /// `NotFound` for a level the install has no wave for.
    pub(super) fn install_row(&self, table: CopTable, level: u32) -> Result<HeatRow, blackbox_modding::abi::BbStatus> {
        let db = self.database()?;
        let row = match table {
            CopTable::Roam => heat_row(&db, level),
            CopTable::Race => race_heat_row(&db, level),
        };
        row.ok_or(blackbox_modding::abi::BB_ERR_NOT_FOUND)
    }

    /// The install's attribute database, shared by the session (see `nfsmw_data::shared::attributes`).
    fn database(&self) -> Result<Arc<Database>, blackbox_modding::abi::BbStatus> {
        let install = self.install.borrow();
        let dir = install.as_ref().ok_or(blackbox_modding::abi::BB_ERR_NOT_READY)?;
        nfsmw_data::shared::attributes(dir).map_err(|_| blackbox_modding::abi::BB_ERR_HOST)
    }

    /// The effects of the nitrous variant the player chose, when it is a mod's (`variant_profile`): `NITROUS/<value>/profile.toml`.
    pub fn nitrous_profile(&self) -> Option<Arc<NitrousProfile>> {
        self.variant_profile(&NITROUS_KIND, &self.nitrous_cache, parse_nitrous_profile)
    }

    /// The look of the tire smoke variant the player chose, when it is a mod's: `TIRESMOKE/<value>/profile.toml`.
    pub fn tire_smoke_profile(&self) -> Option<Arc<TireSmokeProfile>> {
        self.variant_profile(&TIRE_SMOKE_KIND, &self.tire_smoke_cache, parse_tire_smoke_profile)
    }

    /// The collision sparks of the variant the player chose, when it is a mod's: `SPARKS/<value>/profile.toml`.
    pub fn collision_sparks_profile(&self) -> Option<Arc<SparksProfile>> {
        self.variant_profile(&COLLISION_SPARKS_KIND, &self.collision_sparks_cache, parse_sparks_profile)
    }

    /// The restored line sparks of the variant the player chose, when it is a mod's: `XENON/<value>/profile.toml`.
    pub fn xenon_sparks_profile(&self) -> Option<Arc<XenonProfile>> {
        self.variant_profile(&XENON_SPARKS_KIND, &self.xenon_sparks_cache, parse_xenon_profile)
    }

    /// The wind variant the player chose, when it is a mod's: `WIND/<value>/profile.toml`.
    pub fn wind_profile(&self) -> Option<Arc<WindProfile>> {
        self.variant_profile(&WIND_KIND, &self.wind_cache, parse_wind_profile)
    }

    /// The skid mark variant the player chose, when it is a mod's: `SKIDMARKS/<value>/profile.toml`.
    pub fn skid_marks_profile(&self) -> Option<Arc<SkidMarksProfile>> {
        self.variant_profile(&SKID_MARKS_KIND, &self.skid_marks_cache, parse_skid_marks_profile)
    }

    /// The rain splash variant the player chose, when it is a mod's: `RAINSPLASH/<value>/profile.toml`.
    pub fn rain_splash_profile(&self) -> Option<Arc<RainSplashProfile>> {
        self.variant_profile(&RAIN_SPLASH_KIND, &self.rain_splash_cache, parse_rain_splash_profile)
    }

    /// The wet road variant the player chose, when it is a mod's: `WETROAD/<value>/profile.toml`.
    pub fn wet_road_profile(&self) -> Option<Arc<WetRoadProfile>> {
        self.variant_profile(&WET_ROAD_KIND, &self.wet_road_cache, parse_wet_road_profile)
    }

    /// The sky variant the player chose, when it is a mod's: `SKY/<value>/profile.toml`. The option is the one the replacement sets
    /// of kind `sky` create (`replace.rs`).
    pub fn sky_profile(&self) -> Option<Arc<SkyProfile>> {
        self.variant_profile(&SKY_KIND, &self.sky_cache, parse_sky_profile)
    }

    /// The trees variant the player chose, when it is a mod's: `TREES/<value>/profile.toml`.
    pub fn trees_profile(&self) -> Option<Arc<ModelSwapProfile>> {
        self.variant_profile(&TREES_KIND, &self.trees_cache, parse_model_swap_profile)
    }

    /// The colour grading variant the player chose, when it is a mod's: `GRADING/<value>/profile.toml`.
    pub fn grading_profile(&self) -> Option<Arc<GradingProfile>> {
        self.variant_profile(&GRADING_KIND, &self.grading_cache, parse_grading_profile)
    }

    /// The profiles of every kind of variant the player chose, for the scene (`EffectVariants`). A new kind adds its field here.
    pub fn effect_variants(&self) -> EffectVariants {
        EffectVariants {
            nitrous: self.nitrous_profile(),
            tire_smoke: self.tire_smoke_profile(),
            collision_sparks: self.collision_sparks_profile(),
            xenon_sparks: self.xenon_sparks_profile(),
            wind: self.wind_profile(),
            skid_marks: self.skid_marks_profile(),
            rain_splash: self.rain_splash_profile(),
            wet_road: self.wet_road_profile(),
            grading: self.grading_look(),
            sky: self.sky_profile(),
        }
    }

    /// Copy the scene's clock, car, camera and track in, so the mods read this frame's state. Called before the mods run.
    pub fn sync(&self, scene: &mut dyn Scene) {
        self.clock.set(time::read(scene));
        self.vehicle.set(scene.player_car());
        *self.engine.borrow_mut() = scene.engine_readout();
        self.camera.set(scene.camera_readout());
        *self.world.borrow_mut() = scene.world_info();
        self.handling_frame(scene);
    }

    /// Fire the hotkeys `pressed` reports as pressed this frame. The callbacks run one by one, with no borrow of the
    /// table held, so a callback may register or remove hotkeys.
    pub fn press(&self, pressed: impl Fn(KeyCode) -> bool) {
        let due: Vec<Rc<HotkeyHandler>> = self
            .hotkeys
            .borrow()
            .iter()
            .filter(|hotkey| hotkey.key.is_some_and(&pressed))
            .map(|hotkey| hotkey.handler.clone())
            .collect();
        for handler in due {
            (*handler)();
        }
    }

    /// Make the scene and the console take what the mods asked for this frame: the clock changes, the world changes, the
    /// blips, and the console lines, which run from the next frame on.
    pub fn apply(&self, scene: &mut dyn Scene, console: &mut Console) {
        let requests = std::mem::take(&mut *self.clock_requests.borrow_mut());
        time::apply(requests, scene);
        let requests = std::mem::take(&mut *self.world_requests.borrow_mut());
        world::apply(requests, scene);
        scene.set_mod_blips(&map::minimap_blips(self));
        scene.set_effect_variants(&self.effect_variants());
        self.handling_frame(scene);
        self.publish_replacements();
        self.publish_road_looks();
        let lines = std::mem::take(&mut *self.queued_lines.borrow_mut());
        console.queue_lines(lines);
    }
}
