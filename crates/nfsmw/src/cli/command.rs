//! The subcommands: what `nfsmw <command>` runs.

use clap::{Parser, Subcommand};

use super::Cli;
use super::career_args::CareerRunArgs;
use super::parse::parse_xy;
use super::race_args::RaceRunArgs;
use super::view_args::ViewArgs;

#[derive(Subcommand)]
pub enum Command {
    /// Find the install and check that it is usable.
    CheckInstall,
    /// First-run setup: asks for the install folder and window mode, then saves them to the config file.
    Setup,
    /// List every key, button and stick binding.
    #[command(visible_alias = "bindings")]
    Keys,
    /// List the cars in the install.
    ListCars,
    /// List the shared scenery models (poles, cones...) of the city, one name per line.
    ListAssets,
    /// Show a car assembled from its stock parts (drag to orbit, scroll to zoom, Esc to quit).
    ViewCar {
        /// Car folder name under CARS/, e.g. BMWM3GTR.
        #[arg(default_value = "BMWM3GTR")]
        car: String,
        /// Level of detail to show (A = highest ... E = lowest).
        #[arg(long, default_value = "A")]
        lod: char,
        /// Show every solid of the LOD at the origin (decals, damage, every kit) instead of the assembled car.
        #[arg(long)]
        all_parts: bool,
        /// Build a preset car from the game's PresetRides (e.g. CE_GTRSTREET) instead of the stock car.
        #[arg(long, value_name = "NAME")]
        preset: Option<String>,
        /// Pick auto-shop parts by number, as the `parts` console command lists them: `--part paint=12 --part vinyl=30`
        /// (body, spoiler, hood, roof, rims, paint, tint, rimpaint or vinyl).
        #[arg(long = "part", value_name = "CATEGORY=N")]
        parts: Vec<String>,
        /// Camera yaw in degrees.
        #[arg(long, default_value_t = 35.0, allow_negative_numbers = true)]
        yaw: f32,
        /// Camera zoom: the camera's distance is divided by this, to look at a part up close.
        #[arg(long, default_value_t = 1.0)]
        zoom: f32,
        /// Camera pitch in degrees (the default looks down a little).
        #[arg(long, allow_negative_numbers = true)]
        pitch: Option<f32>,
        /// Height in metres the camera looks at (the middle of the car by default), to bring a part into the middle.
        #[arg(long, value_name = "METRES")]
        focus_height: Option<f32>,
        /// The state of a bike's rider: `speed=-5,clutch=1,throttle=1,brake=0.5,lean=0.6,tuck=1` (speed in km/h, a negative one rolls the
        /// bike back; a key left out is 0). The default is a bike standing.
        #[arg(long, value_name = "KEY=VALUE,...")]
        rider_state: Option<String>,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// Browse every car in the install: a searchable list on the left, the chosen car on the right with its
    /// wheels turning and the front pair steering (Esc quits).
    AssetViewer {
        /// The car to start with: a folder name under CARS/, or a unique start of one.
        #[arg(default_value = "BMWM3GTR")]
        car: String,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// Browse the shared scenery models (poles, cones, bins...): a searchable list on the left, the chosen model
    /// on the right (Esc quits).
    ViewAssets {
        /// The model to start with, or a unique start of its name; the first one when left out.
        name: Option<String>,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// Play a movie from MOVIES/ full screen (Esc quits): `nfsmw play-movie ealogo`.
    PlayMovie {
        /// Movie name or a unique start of it, e.g. ealogo or blacklist_03.
        name: String,
        /// Start this many seconds in (the video before it is decoded and dropped; the sound still starts at 0).
        #[arg(long, default_value_t = 0.0)]
        start: f32,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// List the movies in the install.
    ListMovies,
    /// Play (the default with no command): the boot movies, the title screen, the main menu, free roam (Esc or
    /// Start pauses) and the settings.
    Play {
        /// Start at the main menu instead of the boot movies, the title screen and the profile step.
        #[arg(long)]
        skip_boot: bool,
        /// Start driving at once (free roam with the stock car).
        #[arg(long, conflicts_with = "skip_boot")]
        drive: bool,
        /// Start at the profile step of the boot flow: the list of saved aliases, or the question to create one when none
        /// is saved, then the main menu (for tests and screenshots, with a --ui-script).
        #[arg(long, hide = true, conflicts_with_all = ["skip_boot", "drive"])]
        aliases: bool,
        /// A scripted pad for tests and screenshots, e.g. "wait 1;right;accept" (replaces the input and the clock).
        #[arg(long, hide = true, value_name = "SCRIPT")]
        ui_script: Option<String>,
        /// With --ui-script: run the whole boot flow (movies, title screen, profile step) as an unscripted start does.
        #[arg(long, hide = true, requires = "ui_script", conflicts_with_all = ["skip_boot", "drive", "aliases"])]
        boot_flow: bool,
        #[command(flatten)]
        race_run: RaceRunArgs,
        #[command(flatten)]
        career_run: CareerRunArgs,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// Show one FEng screen on its own: `nfsmw view-screen MainMenu.fng --screenshot out.png`.
    ViewScreen {
        /// File name of the screen, in any case.
        name: String,
        /// Show it as the pause menu does (the in-game look of the option screens).
        #[arg(long)]
        pause: bool,
        /// For Pause_Main.fng and MainMenu_Sub.fng: the option categories.
        #[arg(long)]
        options: bool,
        /// Preview a safe-house screen with an in-memory career, without reading or writing a profile.
        #[arg(long, hide = true, conflicts_with_all = ["pause", "options"])]
        safehouse: bool,
        /// Open the screen as the Blacklist sequence does: a rival's bio with the introduction.
        #[arg(long, hide = true, requires = "safehouse")]
        sequence: bool,
        /// Preview the SMS inbox with an in-memory career holding these delivered messages, oldest first: `--sms 15,17,123`.
        #[arg(long, hide = true, value_name = "IDS", value_delimiter = ',', conflicts_with_all = ["pause", "options"])]
        sms: Vec<u32>,
        /// For the option screens: audio, video, gameplay, player, hud, controls or discord.
        #[arg(long, default_value = "audio")]
        category: String,
        /// A scripted pad for tests and screenshots (see play); with --screenshot the default is "wait 2".
        #[arg(long, value_name = "SCRIPT")]
        ui_script: Option<String>,
        /// Fix the 3D backdrop whatever the screen asks for, to check a look offscreen: main, car or safehouse.
        #[arg(long, hide = true, value_name = "LOOK")]
        look: Option<String>,
        /// For --look car or safehouse: the car folder under CARS/ and optionally a preset, as BMWM3GTRE46:M3GTRCAREERSTART.
        #[arg(long, hide = true, value_name = "CAR[:PRESET]", requires = "look")]
        car: Option<String>,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// Browse every FEng screen in the install: a searchable list on the left, the chosen screen over a flat backdrop
    /// with the camera off (Esc quits). `nfsmw feng-viewer MainMenu.fng --screenshot out.png` shows one at once.
    FengViewer {
        /// The screen to start with, in any case; the first one when left out.
        name: Option<String>,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// Browse every sound of the install: a searchable list on the left, and a mini player at the bottom (previous, next,
    /// pause or play, and a slider that follows the sound). Clicking a sound plays it; Space pauses, Left and Right step.
    /// `nfsmw sound-viewer FE_MB.abk` starts on that bank (Esc quits).
    SoundViewer {
        /// The bank to start on, with or without its folder, in any case; the first sound when left out.
        bank: Option<String>,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// List the FEng screens (menus, in-game screens) in the install.
    ListScreens,
    /// Search the English language table: text containing FILTER, or one label as 0xHASH.
    Strings {
        /// Part of the text, or 0xHASH.
        #[arg(required_unless_present = "match_catalog")]
        filter: Option<String>,
        /// List the rewrite's English messages whose text a game label already has (they should use the label).
        #[arg(long)]
        match_catalog: bool,
    },
    /// Print the objects, scripts and message responses of one FEng screen: `nfsmw dump-screen MainMenu.fng`.
    DumpScreen {
        /// File name of the screen, in any case.
        name: String,
    },
    /// Print the skeletons and animation banks of one bundle, and with --bank the decoded frames of one animation:
    /// `nfsmw dump-anim NIS/Scene_IntroNis05_BundleB.bun --bank <name> --sample 5`.
    DumpAnim {
        /// Bundle path relative to the install, e.g. NIS/Scene_IntroNis05_BundleB.bun.
        path: String,
        /// The animation to show in detail, by its name in the bank.
        #[arg(long, value_name = "NAME")]
        bank: Option<String>,
        /// How many evenly spaced frames of --bank to decode and print.
        #[arg(long, value_name = "N", requires = "bank", value_parser = clap::value_parser!(u32).range(1..))]
        sample: Option<u32>,
    },
    /// Play NIS scenes to their end with no window and no sound and print a JSON report: the car each channel drives,
    /// the camera, the frames played, the events and the fallbacks. With no scene, every step of the career prologue:
    /// `nfsmw nis-report IntroNis05 --event 16.2.3`.
    NisReport {
        /// The scene, e.g. IntroNis05; the whole prologue when left out.
        scene: Option<String>,
        /// Stand the scene as this career event's intro does (its racers and camera track), e.g. 16.2.3.
        #[arg(long, value_name = "EVENT", requires = "scene")]
        event: Option<String>,
    },
    /// Show a skeleton of a bundle as sticks, one box per bone, animated by one of its clips (drag to orbit, scroll to
    /// zoom, Esc to quit): `nfsmw view-anim NIS/Scene_ArrestF02_BundleB.bun --clip <name> --time 1`.
    ViewAnim {
        /// Bundle path relative to the install, e.g. NIS/Scene_ArrestF02_BundleB.bun.
        path: String,
        /// The skeleton to show, by its rig name; the bundle's first one when left out.
        #[arg(long, value_name = "RIG")]
        skeleton: Option<String>,
        /// The clip to play, by its name in the banks; the first one that drives the skeleton when left out.
        #[arg(long, value_name = "NAME")]
        clip: Option<String>,
        /// The clip time, in seconds, to start at; the clip loops from there.
        #[arg(long, value_name = "SECS", default_value_t = 0.0)]
        time: f32,
        #[command(flatten)]
        view: ViewArgs,
    },
    /// Fly through the city (WASD + mouse to look; Shift = fast; Esc frees the mouse, again to quit).
    ViewWorld {
        /// Start position on the map as X,Y (default: the centre of the city).
        #[arg(long, value_name = "X,Y", value_parser = parse_xy, allow_hyphen_values = true)]
        at: Option<[f32; 2]>,
        /// Start height above the ground, in metres.
        #[arg(long, default_value_t = 40.0)]
        height: f32,
        /// Initial heading in degrees (0 = +X).
        #[arg(long, default_value_t = 45.0, allow_negative_numbers = true)]
        heading: f32,
        /// Initial pitch in degrees (negative looks down).
        #[arg(long, default_value_t = -20.0, allow_negative_numbers = true)]
        pitch: f32,
        /// Distance in metres at which the fog is complete (it starts at half of it).
        #[arg(long, default_value_t = 3000.0)]
        fog_distance: f32,
        /// For --screenshot: wait until every tile of the camera's zone has loaded before capturing.
        #[arg(long)]
        wait_for_load: bool,
        /// Drive a car instead of flying: a car folder or unique prefix (default BMWM3GTR). The car
        /// is put on the road nearest to --at (WASD or arrows, Space handbrake, E/Q gears, Left Shift
        /// nitrous, R reset, F free camera; `nfsmw keys` lists them all).
        #[arg(long, value_name = "CAR", num_args = 0..=1, default_missing_value = "BMWM3GTR")]
        drive: Option<String>,
        /// With --drive: a scripted driver, e.g. "3:throttle=1;2:throttle=1,steer=0.4;1:brake=1".
        #[arg(long, value_name = "SCRIPT", hide = true, requires = "drive")]
        drive_script: Option<String>,
        /// Skip the race intro so a scripted screenshot can start its countdown on the grid.
        #[arg(long, hide = true, requires = "race")]
        skip_cinematics: bool,
        #[command(flatten)]
        race_run: RaceRunArgs,
        #[command(flatten)]
        view: ViewArgs,
    },
}

impl Command {
    /// The viewer options of a command that opens a window.
    pub fn view_args(&self) -> Option<&ViewArgs> {
        match self {
            Self::ViewCar { view, .. }
            | Self::AssetViewer { view, .. }
            | Self::ViewAssets { view, .. }
            | Self::PlayMovie { view, .. }
            | Self::Play { view, .. }
            | Self::ViewScreen { view, .. }
            | Self::FengViewer { view, .. }
            | Self::SoundViewer { view, .. }
            | Self::ViewAnim { view, .. }
            | Self::ViewWorld { view, .. } => Some(view),
            Self::CheckInstall
            | Self::Setup
            | Self::Keys
            | Self::ListCars
            | Self::ListAssets
            | Self::ListMovies
            | Self::ListScreens
            | Self::Strings { .. }
            | Self::DumpScreen { .. }
            | Self::DumpAnim { .. }
            | Self::NisReport { .. } => None,
        }
    }

    /// The unattended race run's options of a command that drives.
    pub fn race_run(&self) -> Option<&RaceRunArgs> {
        match self {
            Self::Play { race_run, .. } | Self::ViewWorld { race_run, .. } => Some(race_run),
            _ => None,
        }
    }

    /// What running `nfsmw` with no command does: `play` with every option left to the settings.
    pub fn play() -> Self {
        let Some(play) = Cli::parse_from(["nfsmw", "play"]).command else { unreachable!("play is a command") };
        play
    }
}
