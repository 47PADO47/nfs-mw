//! What the launcher knows, and what happens each frame. What a press does is in [`crate::actions`]; how it looks is in [`crate::ui`].

use crate::i18n::t;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

use eframe::egui::{Color32, Context, Key, RawInput, Rect, TextureHandle, TextureOptions, Ui, UiBuilder, pos2, vec2};
use nfsmw_config::modding::other_games::{self, Place};
use nfsmw_config::modding::policy;
use nfsmw_config::settings::advanced::TOOK;
use toml::Table;

use crate::choices::Own;
use crate::exchange::Undo;
use crate::game_files::{self, Install};
use crate::i18n::{self, Language};
use crate::job::{Job, take};
use crate::library::Library;
use crate::mod_files::Found;
use crate::pad::Pad;
use crate::paths::Paths;
use crate::play::{Failure, Running};
use crate::shot::Shot;
use crate::ui::widgets::Mark;
use crate::ui::{self, dialog::Dialog};
use crate::updates::{Answer, Build};
use crate::{config, front, updates};

mod page;
pub use page::Page;

/// What a file dialog was opened for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Game,
    /// The disc images, then the folder to copy to.
    Discs,
    Xbox,
    CopyTo,
    /// Another game, by its place in [`other_games::KNOWN`].
    Other(usize),
    ModsFolder,
    ModFolder,
    ModArchive,
    /// The file to write the settings to.
    Export,
    /// The file to take settings from.
    Import,
}

/// What a job did with the mods folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Done {
    /// The mod with this id is there now.
    Added(String),
    Cancelled,
    Removed,
}

impl Done {
    pub fn told(&self) -> String {
        match self {
            Done::Added(_) => t!("mod-installed"),
            Done::Removed => t!("mod-removed"),
            Done::Cancelled => t!("mod-cancelled"),
        }
    }
}

/// What the Mods page remembers.
#[derive(Default)]
pub struct ModsView {
    pub category: Option<nfsmw_config::modding::catalog::Category>,
    pub filter: nfsmw_config::modding::catalog::Filter,
    pub grouped: bool,
    pub profiles: bool,
    pub sets: Option<Table>,
    pub name: String,
    pub search: String,
    pub chosen: Option<String>,
}

pub struct App {
    pub paths: Paths,
    pub own: Own,
    pub build: Build,
    /// The game's config file as it was last read, or why it does not read.
    pub config: Table,
    /// What the game took for the settings on Auto when it last ran.
    pub took: Table,
    pub config_error: Option<String>,
    pub page: Page,
    /// The Settings page shows its second part.
    pub advanced: bool,
    /// The way back from the last import.
    pub undo: Option<Undo>,
    /// The step of the first start, while that is going on.
    pub setup: Option<usize>,
    pub game: Option<Install>,
    pub found: Vec<Install>,
    pub searching: Option<Job<Vec<Install>>>,
    pub places: Vec<Place>,
    pub setup_games: crate::choices::SetupGames,
    pub picking: Option<(Pick, Job<Vec<PathBuf>>)>,
    pub discs: Vec<PathBuf>,
    pub xbox: ui::xbox::Artwork,
    pub importing: Option<Job<Result<PathBuf, String>>>,
    pub library: Rc<Library>,
    pub reading: Option<Job<Library>>,
    /// Something changed while the mods were being read.
    pub stale: bool,
    pub looking: Option<Job<Result<Vec<Found>, String>>>,
    pub adding: Option<Job<Result<Done, String>>>,
    pub browser: ui::source_page::Browser,
    pub mods: ModsView,
    pub gallery: Option<ui::pictures::Gallery>,
    pub picture: Option<(PathBuf, Option<TextureHandle>)>,
    pub loading_picture: Option<Job<Option<eframe::egui::ColorImage>>>,
    pub dialog: Option<Dialog>,
    pub message: Option<(Mark, String)>,
    pub checking: Option<Job<updates::News>>,
    pub upgrade: ui::updates::Upgrade,
    pub graphics_files: ui::vendor::GraphicsFiles,
    pub answer: Option<Result<Answer, String>>,
    pub repository: String,
    pub follow: String,
    pub running: Option<Running>,
    pub failure: Option<Failure>,
    pub report: Option<ui::report::View>,
    art: Option<TextureHandle>,
    drawing: Option<Job<eframe::egui::ColorImage>>,
    pad: Option<Pad>,
    shot: Option<Shot>,
}

impl App {
    pub fn new(ctx: &Context, paths: Paths, shot: Option<Shot>, settings: &Table) -> Self {
        ui::theme::install(ctx);
        let build = Build::read(&paths.build);
        let own = Own::read(settings, &build);
        let source = updates::Source::of(&own, &build);
        let first = !paths.config.is_file();
        let mut app = Self {
            own,
            build,
            config: Table::new(),
            took: Table::new(),
            config_error: None,
            page: Page::Play,
            advanced: false,
            undo: None,
            setup: None,
            game: None,
            found: Vec::new(),
            searching: Some(Job::start(ctx, |_| game_files::search())),
            places: Vec::new(),
            setup_games: crate::choices::SetupGames::read(settings),
            picking: None,
            discs: Vec::new(),
            xbox: Default::default(),
            importing: None,
            library: Rc::default(),
            reading: None,
            stale: false,
            looking: None,
            adding: None,
            browser: Default::default(),
            mods: ModsView { grouped: true, ..Default::default() },
            gallery: None,
            picture: None,
            loading_picture: None,
            dialog: None,
            message: None,
            checking: None,
            upgrade: ui::updates::Upgrade::new(&paths.build),
            graphics_files: ui::vendor::GraphicsFiles::new(ctx, &paths.build),
            answer: None,
            repository: source.repository,
            follow: source.follow,
            running: None,
            failure: None,
            report: None,
            art: None,
            drawing: Some(Job::start(ctx, |_| ui::art::draw())),
            pad: shot.is_none().then(|| Pad::listen(ctx)),
            paths,
            shot,
        };
        app.reload(ctx);
        app.setup = (first || !app.is_ready()).then_some(0);
        if let Some(shot) = &app.shot {
            app.page = shot.page.unwrap_or(app.page);
            app.setup = shot.step.or(app.setup.filter(|_| shot.page.is_none()));
            app.mods.chosen = shot.chosen.clone();
            #[cfg(debug_assertions)]
            if let Some(repo) = shot.chosen.as_deref().and_then(|s| s.strip_prefix("source:"))
                && let Some(path) = shot.pick.as_deref()
                && let Err(e) = app.browser.example(path, repo)
            {
                app.message = Some((Mark::Bad, e.to_string()));
            }
        }
        if app.setup.is_some() {
            app.browser.begin_setup(ctx, settings, app.paths.launcher.clone());
        }
        if app.own.check_updates {
            app.check_updates(ctx);
        }
        app
    }

    /// This run only takes a picture.
    pub fn is_shot(&self) -> bool {
        self.shot.is_some()
    }

    /// The path such a run gives instead of asking for one.
    pub fn shot_pick(&self) -> Option<PathBuf> {
        self.shot.as_ref()?.pick.clone()
    }

    pub fn is_ready(&self) -> bool {
        self.game.as_ref().is_some_and(Install::is_ready)
    }

    /// Read the config file again, and everything that follows from it.
    pub fn reload(&mut self, ctx: &Context) {
        self.took = config::read(&self.paths.config.with_file_name(TOOK)).unwrap_or_default();
        match config::read(&self.paths.config) {
            Ok(table) => (self.config, self.config_error) = (table, None),
            Err(error) => self.config_error = Some(format!("{error:#}")),
        }
        self.game = game_files::current(&self.config);
        let env = |name: &str| std::env::var(name).ok();
        self.places = other_games::find(&self.config, &env, self.game_dir().unwrap_or(Path::new("")));
        self.read_library(ctx);
    }

    pub fn game_dir(&self) -> Option<&Path> {
        self.game.as_ref().map(|game| game.dir.as_path())
    }

    fn title(ctx: &Context) {
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Title(i18n::t!("window-title")));
    }

    pub fn language_switch(&mut self, ui: &mut Ui) {
        let current = i18n::current();
        let pressed = ui.push_id("launcher language", |ui| {
            ui.horizontal(|ui| {
                let mut selected = None;
                for language in Language::ALL {
                    if ui.selectable_label(language == current, language.name()).clicked() {
                        selected = Some(language);
                    }
                }
                selected
            })
            .inner
        });
        let Some(language) = pressed.inner.filter(|&language| self.own.language != Some(language)) else { return };
        self.own.language = Some(language);
        i18n::set(language);
        Self::title(ui.ctx());
        self.message = None;
        self.browser.forget_skipped();
        self.graphics_files.clear_message();
        self.save_own(ui.ctx());
    }

    /// Read the mods again, on a thread.
    pub fn read_library(&mut self, ctx: &Context) {
        if self.reading.is_some() {
            self.stale = true;
            return;
        }
        let (file, game) = (self.paths.config.clone(), self.game_dir().map(Path::to_path_buf));
        let roots = policy::roots(Some(&file), self.own.mods_dir.as_deref());
        let language = i18n::current();
        self.reading = Some(Job::start(ctx, move |_| Library::read(&file, &roots, game.as_deref(), language)));
    }

    /// Take what the threads have finished.
    fn collect(&mut self, ctx: &Context) {
        if let Some(found) = take(&mut self.searching) {
            self.found = found;
            self.use_found(ctx);
        }
        if let Some(library) = take(&mut self.reading) {
            if library.language == i18n::current() {
                self.library = Rc::new(library);
            }
            if std::mem::take(&mut self.stale) {
                self.read_library(ctx);
            }
        }
        if let Some(picture) = take(&mut self.drawing) {
            self.art = Some(ctx.load_texture("art", picture, TextureOptions::LINEAR));
        }
        if let Some(picture) = take(&mut self.loading_picture)
            && let Some((path, slot)) = &mut self.picture
        {
            let name = path.display().to_string();
            *slot = picture.map(|picture| ctx.load_texture(name, picture, TextureOptions::LINEAR));
        }
        self.collect_update(ctx);
        self.collect_actions(ctx);
        self.collect_xbox(ctx);
        self.collect_sources(ctx);
        self.watch_game(ctx);
        self.collect_report(ctx);
    }

    fn watch_game(&mut self, ctx: &Context) {
        let Some(running) = &mut self.running else { return };
        let Some(end) = running.poll() else {
            // Not before the game's window is in front, or it would open behind the other windows.
            if running.launcher_open && !front::is_own() {
                running.launcher_open = false;
                ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(true));
            }
            ctx.request_repaint_after(Duration::from_millis(if running.launcher_open { 100 } else { 500 }));
            return;
        };
        self.running = None;
        self.failure = end.err();
        if self.failure.is_some() {
            self.page = Page::Play;
            self.report = None;
        }
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Minimized(false));
        ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Focus);
        // The player may have changed settings and mods in the game.
        self.reload(ctx);
    }

    fn keys(&mut self, ctx: &Context) {
        let typing = ctx.text_edit_focused();
        let pressed = |key| ctx.input_mut(|input| input.consume_key(Default::default(), key));
        if self.dialog.is_some() {
            if pressed(Key::Escape) {
                self.dialog = None;
            }
            return;
        }
        if let Some(step) = self.setup {
            if !typing && pressed(Key::Escape) {
                match self.browser.installing() || self.browser.reviewing() {
                    true => self.browser.back(),
                    false => self.setup = step.checked_sub(1),
                }
                self.message = None;
            }
            return;
        }
        if typing || self.xbox.installing.is_some() {
            return;
        }
        if self.page == Page::Files && self.xbox.open && pressed(Key::Escape) {
            self.xbox.open = false;
            self.message = None;
            return;
        }
        if self.browser.open && self.page == Page::Mods && pressed(Key::Escape) {
            self.browser.back();
            return;
        }
        if self.browser.installing() {
            return;
        }
        if pressed(Key::PageDown) {
            self.page = self.page.beside(1);
        }
        if pressed(Key::PageUp) {
            self.page = self.page.beside(-1);
        }
        if pressed(Key::Escape) {
            let inside = self.page == Page::Settings && self.advanced;
            self.advanced = false;
            self.page = if inside { Page::Settings } else { Page::Play };
        }
    }

    fn is_busy(&self) -> bool {
        self.searching.is_some()
            || self.reading.is_some()
            || self.checking.is_some()
            || self.upgrade.busy()
            || self.report.as_ref().is_some_and(ui::report::View::busy)
            || self.graphics_files.busy()
            || self.art.is_none()
            || self.adding.is_some()
            || self.xbox.checking.is_some()
            || self.picking.is_some()
            || self.running.is_some()
            || self.looking.is_some()
            || self.loading_picture.is_some()
            || self.gallery.as_ref().is_some_and(ui::pictures::Gallery::busy)
            || self.browser.busy()
    }

    fn picture_behind(&self, ui: &Ui, rect: Rect) {
        let painter = ui.painter();
        painter.rect_filled(rect, 0.0, ui::theme::INK);
        let Some(art) = &self.art else { return };
        // Fill the window and keep the shape of the picture.
        let (window, picture) = (rect.aspect_ratio(), art.aspect_ratio());
        let shown = vec2((window / picture).min(1.0), (picture / window).min(1.0));
        let uv = Rect::from_center_size(pos2(0.5, 0.5), shown);
        painter.image(art.id(), rect, uv, Color32::WHITE);
        // The picture is for the front page. Elsewhere it steps back behind the text.
        let front = self.setup.is_none() && self.page == Page::Play && self.failure.is_none();
        if !front || self.report.is_some() {
            painter.rect_filled(rect, 0.0, ui::theme::INK.gamma_multiply(0.45));
        }
    }
}

impl eframe::App for App {
    fn raw_input_hook(&mut self, _: &Context, input: &mut RawInput) {
        if let Some(pad) = &self.pad {
            pad.feed(input);
        }
        if let Some(shot) = &mut self.shot {
            shot.feed(input);
        }
    }

    fn logic(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        self.collect(ctx);
        let modal = self.graphics_files.open();
        self.graphics_files.collect(ctx);
        if modal || self.graphics_files.open() || self.gallery.is_some() || self.upgrade.busy() {
            return;
        }
        if self.report.is_some() {
            if ctx.input_mut(|input| input.consume_key(Default::default(), Key::Escape)) {
                self.report = None;
            }
            return;
        }
        self.keys(ctx);
        if !self.browser.installing() && !self.browser.reviewing() {
            self.take_dropped(ctx);
        }
    }

    fn ui(&mut self, ui: &mut Ui, _: &mut eframe::Frame) {
        let whole = ui.ctx().viewport_rect();
        self.picture_behind(ui, whole);
        let enlarged = self.gallery.is_some();
        if !enlarged {
            ui::frame::show(ui, whole);
        }
        let menu = Rect::from_min_max(whole.min + vec2(40.0, 64.0), pos2(whole.left() + 330.0, whole.bottom() - 24.0));
        let page = Rect::from_min_max(pos2(menu.right() + 22.0, whole.top() + 64.0), whole.max - vec2(40.0, 24.0));
        ui.add_enabled_ui(!enlarged && self.dialog.is_none(), |ui| {
            if self.graphics_files.open() {
                ui.scope_builder(UiBuilder::new().max_rect(menu), ui::frame::name);
                ui.scope_builder(UiBuilder::new().max_rect(page), |ui| self.graphics_files.overlay(ui));
                return;
            }
            if self.report.is_some() {
                ui.scope_builder(UiBuilder::new().max_rect(menu), ui::report::guide);
                ui.scope_builder(UiBuilder::new().max_rect(page), |ui| self.show_report(ui));
                return;
            }
            if let Some(step) = self.setup {
                self.show_setup(ui, menu, page, step);
                return;
            }
            ui.scope_builder(UiBuilder::new().max_rect(menu), |ui| {
                ui.add_enabled_ui(
                    self.xbox.installing.is_none() && !self.browser.installing() && !self.upgrade.busy(),
                    |ui| self.show_menu(ui),
                );
            });
            ui.scope_builder(UiBuilder::new().max_rect(page), |ui| match self.page {
                Page::Play => self.show_home(ui),
                Page::Files if self.xbox.open => self.show_xbox(ui),
                Page::Files => self.show_files(ui),
                Page::Settings if self.advanced => self.show_advanced(ui),
                Page::Settings => self.show_settings(ui),
                Page::Mods => self.show_mods(ui),
                Page::Updates => self.show_updates(ui),
                Page::About => ui::about::show(ui, &self.build),
            });
        });
        self.show_dialog(ui);
        if enlarged && self.gallery.as_mut().is_some_and(|viewer| viewer.show(ui)) {
            self.gallery = None;
        }
        let busy = self.is_busy();
        if let Some(shot) = &mut self.shot {
            shot.step(ui.ctx(), busy, self.browser.show_progress() || self.upgrade.show_progress());
        }
    }
}
