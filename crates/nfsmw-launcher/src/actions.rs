//! What a press does: file dialogs, saving, copying, the mods, the update check and the start of the game.

use crate::i18n::t;
use std::path::{Path, PathBuf};
use std::process::Command;

use eframe::egui::Context;
use nfsmw_config::modding::catalog::Category;
use nfsmw_config::modding::other_games::{self, KNOWN};
use nfsmw_config::settings::card;
use nfsmw_config::settings::setting::{Choice, Setting};

use crate::app::{App, Done, Pick};
use crate::choices;
use crate::exchange::Incoming;
use crate::game_files;
use crate::job::{Job, take};
use crate::paths::shown;
use crate::ui::dialog::Dialog;
use crate::ui::widgets::Mark;
use crate::updates::{self, Source};
use crate::{exchange, import, library, mod_files, play};

impl App {
    /// Tell the player how something went.
    pub fn say<T, E: std::fmt::Display>(&mut self, result: Result<T, E>, good: impl AsRef<str>) -> Option<T> {
        let good = good.as_ref();
        match result {
            Ok(value) => {
                self.message = (!good.is_empty()).then(|| (Mark::Good, good.to_owned()));
                Some(value)
            }
            Err(error) => {
                self.message = Some((Mark::Bad, format!("{error:#}")));
                None
            }
        }
    }

    /// Open the system's own dialog, on a thread, since it waits for the player.
    pub fn pick(&mut self, ctx: &Context, pick: Pick) {
        if self.picking.is_some() {
            return;
        }
        if let Some(path) = self.shot_pick() {
            self.picking = Some((pick, Job::start(ctx, move |_| vec![path])));
            return;
        }
        let start = match pick {
            Pick::Game | Pick::Other(_) => self.game_dir().and_then(Path::parent).map(Path::to_path_buf),
            Pick::ModsFolder => Some(self.paths.mods(self.own.mods_dir.as_deref())),
            _ => None,
        };
        let job = Job::start(ctx, move |_| {
            let title = match pick {
                Pick::Game => t!("pick-game"),
                Pick::Discs => t!("pick-discs"),
                Pick::Xbox => t!("pick-xbox"),
                Pick::CopyTo => t!("pick-copy-to"),
                Pick::Other(at) => KNOWN[at].name.to_owned(),
                Pick::ModsFolder => t!("pick-mods"),
                Pick::ModFolder => t!("pick-mod"),
                Pick::ModArchive => t!("pick-zip"),
                Pick::Export => t!("pick-export"),
                Pick::Import => t!("pick-import"),
            };
            let mut dialog = rfd::FileDialog::new().set_title(title);
            if let Some(start) = start.filter(|start| start.is_dir()) {
                dialog = dialog.set_directory(start);
            }
            let one = |path: Option<PathBuf>| path.into_iter().collect::<Vec<_>>();
            match pick {
                Pick::Discs => dialog.add_filter(t!("filter-iso"), &["iso"]).pick_files().unwrap_or_default(),
                Pick::Xbox => one(dialog.add_filter(t!("filter-xbox"), &["iso"]).pick_file()),
                Pick::ModArchive => one(dialog.add_filter(t!("filter-zip"), &["zip"]).pick_file()),
                Pick::Export => {
                    one(dialog.add_filter(t!("settings"), &["toml"]).set_file_name(exchange::NAME).save_file())
                }
                Pick::Import => one(dialog.add_filter(t!("settings"), &["toml"]).pick_file()),
                _ => one(dialog.pick_folder()),
            }
        });
        self.picking = Some((pick, job));
    }

    /// Take the results of what the player started.
    pub fn collect_actions(&mut self, ctx: &Context) {
        let mut picked = None;
        if let Some((pick, job)) = self.picking.take() {
            let mut slot = Some(job);
            picked = take(&mut slot).map(|paths| (pick, paths));
            self.picking = slot.map(|job| (pick, job));
        }
        if let Some((pick, paths)) = picked.filter(|(_, paths)| !paths.is_empty()) {
            self.picked(ctx, pick, paths);
        }
        if let Some(result) = take(&mut self.importing)
            && let Some(dir) = self.say(result, t!("copy-ready"))
        {
            self.use_game(ctx, &dir);
        }
        if let Some(result) = take(&mut self.looking)
            && let Some(found) = self.say(result, "")
        {
            self.dialog = Some(Dialog::Add(found));
        }
        if let Some(result) = take(&mut self.adding) {
            if let Some(done) = self.say(result, "") {
                let mark = match done {
                    Done::Cancelled => Mark::Off,
                    _ => Mark::Good,
                };
                self.message = Some((mark, done.told()));
                if let Done::Added(id) = done {
                    self.mods.chosen = Some(id);
                    self.picture = None;
                    self.mods.search.clear();
                    self.mods.category = None;
                    self.mods.filter = Default::default();
                }
            }
            self.read_library(ctx);
        }
    }

    fn picked(&mut self, ctx: &Context, pick: Pick, mut paths: Vec<PathBuf>) {
        let path = paths[0].clone();
        match pick {
            Pick::Game => self.use_game(ctx, &path),
            Pick::Xbox => self.check_xbox(ctx, path),
            Pick::Discs => {
                paths.sort();
                self.discs = paths;
                self.pick(ctx, Pick::CopyTo);
            }
            Pick::CopyTo => self.dialog = Some(Dialog::Copy(path)),
            Pick::Other(at) => {
                let folder = path.display().to_string();
                let saved = other_games::save(&self.paths.config, &KNOWN[at], &folder);
                if let Some(place) = self.say(saved.map_err(operation_error), "")
                    && place.found().is_some()
                    && KNOWN[at].id == "nfsc"
                {
                    self.join_carbon(self.setup.is_none() || self.setup_games.selected("nfsc"));
                }
                self.reload(ctx);
            }
            Pick::ModsFolder => {
                self.own.mods_dir = Some(path);
                self.save_own(ctx);
            }
            Pick::ModFolder | Pick::ModArchive => self.look_at_mod(ctx, path),
            Pick::Export => {
                let saved = exchange::export(&self.paths.config, self.own.ray_tracing, &path);
                self.say(saved.map_err(operation_error), t!("settings-exported", path = shown(&path)));
            }
            Pick::Import => {
                let looked = exchange::look(&self.paths.config, self.own.ray_tracing, &path)
                    .map_err(|error| t!("settings-import-error", error = format!("{error:#}")));
                self.dialog = self.say(looked, "").map(Dialog::Import);
            }
        }
    }

    /// Make the game in `picked` the one to play.
    pub fn use_game(&mut self, ctx: &Context, picked: &Path) {
        let install = game_files::assess_picked(picked);
        if !install.is_ready() {
            self.message = Some((Mark::Bad, format!("{}: {}", install.dir.display(), install.told())));
            return;
        }
        let saved = choices::save_game_dir(&self.paths.config, &install.dir);
        self.say(saved.map_err(operation_error), "");
        self.reload(ctx);
    }

    /// On the first start, take the first complete copy the search found, so "Next" works right away. The player can still press another.
    pub fn use_found(&mut self, ctx: &Context) {
        if self.setup.is_none() || self.is_ready() {
            return;
        }
        let Some(dir) = game_files::first_ready(&self.found).map(Path::to_path_buf) else { return };
        self.use_game(ctx, &dir);
    }

    pub fn copy_discs(&mut self, ctx: &Context, into: PathBuf) {
        let discs = self.discs.clone();
        self.message = None;
        self.importing = Some(Job::start(ctx, move |progress| {
            import::run(&discs, &into, progress).map_err(|error| t!("game-copy-error", error = format!("{error:#}")))
        }));
    }

    /// Put Carbon's city on the map, or take it off.
    pub fn join_carbon(&mut self, on: bool) {
        let place = other_games::find(
            &crate::config::read(&self.paths.config).unwrap_or_default(),
            &|name| std::env::var(name).ok(),
            self.game_dir().unwrap_or(Path::new("")),
        );
        let folder =
            place.iter().find(|place| place.game.id == "nfsc").and_then(|place| place.found()).map(Path::to_path_buf);
        let Some(folder) = folder else { return };
        let saved = choices::save_carbon(&self.paths.config, on, &folder);
        self.say(saved.map_err(operation_error), "");
    }

    pub fn set(&mut self, ctx: &Context, setting: &Setting, choice: &Choice) {
        let saved = choices::save(&self.paths.config, setting, choice, self.graphics_files.card());
        self.say(saved.map_err(operation_error), "");
        self.reload(ctx);
    }

    /// Change the game's settings in a way that takes more than one key.
    pub fn change(&mut self, ctx: &Context, change: impl FnOnce(&mut toml::Table)) {
        let saved = crate::config::edit(&self.paths.config, change);
        self.say(saved.map_err(operation_error), "");
        self.reload(ctx);
    }

    /// Take the settings of a file over.
    pub fn import_settings(&mut self, ctx: &Context, incoming: &Incoming) {
        if self.running.is_some() {
            self.message = Some((Mark::Bad, t!("stop-game-for-settings")));
            return;
        }
        let done = exchange::import(&self.paths.config, self.own.ray_tracing, incoming);
        let Some(undo) = self.say(done.map_err(operation_error), "") else { return };
        let kept = undo.before.as_ref().and_then(|path| path.file_name()).map(|name| name.to_string_lossy());
        let line = match kept {
            Some(name) => t!("settings-imported-backup", name = name.as_ref()),
            None => t!("settings-imported"),
        };
        self.undo = Some(undo);
        self.own.ray_tracing = incoming.ray_tracing.unwrap_or(self.own.ray_tracing);
        self.save_own(ctx);
        if self.message.is_none() {
            self.message = Some((Mark::Good, line));
        }
        self.reload(ctx);
    }

    /// Put the settings from before the last import back.
    pub fn undo_import(&mut self, ctx: &Context) {
        if self.running.is_some() {
            self.message = Some((Mark::Bad, t!("stop-game-for-settings")));
            return;
        }
        let Some(undo) = self.undo.take() else { return };
        self.own.ray_tracing = undo.ray_tracing;
        self.save_own(ctx);
        let done = exchange::undo(&self.paths.config, &undo);
        self.say(done.map_err(operation_error), t!("settings-back"));
        self.reload(ctx);
    }

    pub fn save_own(&mut self, ctx: &Context) {
        let saved = self.own.save(&self.paths.launcher, &self.build);
        self.say(saved.map_err(operation_error), "");
        self.read_library(ctx);
    }

    pub fn toggle_mod(&mut self, ctx: &Context, id: &str) {
        let library = std::rc::Rc::clone(&self.library);
        self.say(library.toggle(id).map_err(operation_error), "");
        self.read_library(ctx);
    }

    /// Switch every mod of a category off, or back on, whatever the list shows now.
    pub fn toggle_category(&mut self, ctx: &Context, category: Category) {
        let library = std::rc::Rc::clone(&self.library);
        let ids: Vec<_> =
            library.items.iter().filter(|i| i.row.category() == category).map(|i| i.row.id.as_str()).collect();
        let done = crate::switches::flip_category(&self.paths, category.label(), &ids);
        self.say(done.map_err(operation_error), "");
        self.read_library(ctx);
    }

    pub fn move_mod(&mut self, ctx: &Context, from: usize, to: usize) {
        let library = std::rc::Rc::clone(&self.library);
        self.say(library.shift(&self.paths.config, from, to).map_err(operation_error), "");
        self.read_library(ctx);
    }

    /// Give every mod its own place back.
    pub fn forget_order(&mut self, ctx: &Context) {
        let saved = nfsmw_config::modding::priority::save(&self.paths.config, &Default::default());
        self.say(saved.map_err(operation_error), t!("mods-order-reset"));
        self.read_library(ctx);
    }

    pub fn set_mod(&mut self, ctx: &Context, id: &str, setting: &blackbox_modding::host::Setting, value: f32) {
        let saved = library::save_setting(&self.paths.config, id, setting, value);
        self.say(saved.map_err(operation_error), "");
        self.read_library(ctx);
    }

    pub fn look_at_mod(&mut self, ctx: &Context, path: PathBuf) {
        if self.adding.is_some() {
            return;
        }
        self.looking = Some(Job::start(ctx, move |_| {
            mod_files::look(&path).map_err(|error| t!("mod-look-error", error = format!("{error:#}")))
        }));
    }

    pub fn add_mod(&mut self, ctx: &Context, found: mod_files::Found) {
        if self.adding.is_some() {
            return;
        }
        let mods = self
            .library
            .items
            .iter()
            .find(|item| item.row.id == found.id)
            .and_then(|item| item.dir.parent())
            .map(Path::to_owned)
            .unwrap_or_else(|| self.paths.mods(self.own.mods_dir.as_deref()));
        self.adding = Some(Job::start(ctx, move |progress| {
            let added = mod_files::add(&found, &mods, progress).map(|_| Done::Added(found.id.clone()));
            added.map_err(|error| t!("mod-add-error", name = &found.name, error = format!("{error:#}")))
        }));
    }

    pub fn remove_mod(&mut self, ctx: &Context, dir: PathBuf) {
        if self.adding.is_some() {
            return;
        }
        self.mods.chosen = None;
        // The recycle bin can take a while.
        self.adding = Some(Job::start(ctx, move |_| {
            mod_files::remove(&dir)
                .map(|()| Done::Removed)
                .map_err(|error| t!("mod-remove-error", error = format!("{error:#}")))
        }));
    }

    /// Files dropped on the window: a mod, or the game's folder.
    pub fn take_dropped(&mut self, ctx: &Context) {
        let dropped = ctx.input(|input| input.raw.dropped_files.first().map(|file| file.path().to_path_buf()));
        let Some(path) = dropped.filter(|_| self.dialog.is_none() && self.xbox.installing.is_none()) else { return };
        if path.is_dir() && game_files::assess_picked(&path).is_ready() {
            return self.use_game(ctx, &path);
        }
        if path.extension().is_some_and(|extension| extension.eq_ignore_ascii_case("iso")) {
            if self.page == crate::app::Page::Files && self.xbox.open {
                return self.check_xbox(ctx, path);
            }
            return self.picked(ctx, Pick::Discs, vec![path]);
        }
        self.page = crate::app::Page::Mods;
        self.look_at_mod(ctx, path);
    }

    pub fn check_updates(&mut self, ctx: &Context) {
        if self.upgrade.busy() || self.checking.is_some() {
            return;
        }
        self.upgrade.clear();
        self.answer = None;
        let build = self.build.clone();
        let source = Source { repository: self.repository.trim().to_owned(), follow: self.follow.trim().to_owned() };
        self.checking = Some(Job::start(ctx, move |_| updates::check(&source, &build)));
    }

    pub fn play(&mut self, ctx: &Context) {
        if self.upgrade.busy() {
            return;
        }
        if self.adding.is_some() {
            self.message = Some((Mark::Caution, t!("mods-install-wait")));
            return;
        }
        self.failure = None;
        // FSR 4 with the API on automatic would start under Vulkan, without it.
        if !self.is_shot() && card::wants_directx(&self.config, self.graphics_files.card()) {
            self.change(ctx, card::take_directx);
        }
        let started = play::start(&self.paths, &self.own, self.game_dir(), self.is_shot());
        if let Some(running) =
            self.say(started.map_err(|error| t!("play-start-error", error = format!("{error:#}"))), "")
        {
            self.running = Some(running);
            self.setup = None;
            ctx.request_repaint();
        }
    }
}

pub(crate) fn operation_error(error: impl std::fmt::Display) -> String {
    t!("operation-error", error = format!("{error:#}"))
}

/// Show a folder, or a page of the project's site, in the system's own program.
pub fn open(target: &str) {
    let is_page = target.starts_with("https://github.com/");
    if !is_page && !Path::new(target).is_dir() {
        return;
    }
    let program = if cfg!(windows) { "explorer.exe" } else { "xdg-open" };
    if let Err(error) = Command::new(program).arg(target).spawn() {
        log::warn!("cannot open {target}: {error}");
    }
}
