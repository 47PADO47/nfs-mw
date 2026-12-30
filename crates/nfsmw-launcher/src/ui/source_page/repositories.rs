//! Remember the chosen sources separately from any listing or network request.
use super::{
    App, Browser, Catalog, Context, Job, Mark, Repo, Selection, Status, Tone, Ui, egui, sources, theme, widgets,
};
use crate::i18n::t;
use crate::{
    config,
    sources::saved::{DEFAULT_SOURCE, Saved},
    ui::mods,
};

impl Browser {
    fn load(&mut self, ctx: &Context, repo: Repo, launcher: std::path::PathBuf) {
        self.reset();
        self.link = repo.link();
        self.work = Some(Job::start(ctx, move |progress| {
            sources::refresh(repo, &launcher, progress).map_err(|e| format!("{e:#}"))
        }));
    }

    pub(crate) fn begin_setup(&mut self, ctx: &Context, settings: &toml::Table, launcher: std::path::PathBuf) {
        let saved = Saved::read(settings);
        self.setup = true;
        if let Some(repo) = saved.default_repo() {
            self.load(ctx, repo, launcher);
        }
    }

    pub(crate) fn leave_setup(&mut self) {
        self.stop_loading();
        *self = Self::default();
    }
}

impl App {
    pub(crate) fn open_sources(&mut self, ctx: &Context) {
        self.message = None;
        self.browser.open = true;
        if self.browser.saved.is_none() {
            let settings = config::read(&self.paths.launcher).unwrap_or_default();
            let saved = Saved::read(&settings);
            if Saved::needs_migration(&settings)
                && let Err(e) = saved.save(&self.paths.launcher)
            {
                self.message = Some((Mark::Caution, t!("sources-save-error", error = e.to_string())));
            }
            self.browser.link = saved.active();
            self.browser.saved = Some(saved);
        }
        if self.browser.listing.is_none()
            && self.browser.work.is_none()
            && let Some(saved) = &self.browser.saved
            && saved.links.contains(&self.browser.link)
            && let Ok(repo) = Repo::parse(&self.browser.link)
        {
            self.browser.load(ctx, repo, self.paths.launcher.clone());
        }
    }

    /// The set of mods the launcher comes with: open its list, and mark every mod that is not installed yet. The player
    /// unmarks what they do not want; the review and the install are those of any other source.
    pub(crate) fn load_preset(&mut self, ctx: &Context) {
        let Ok(repo) = Repo::parse(DEFAULT_SOURCE) else { return };
        self.open_sources(ctx);
        self.change_source(ctx, &repo, false);
        self.browser.preset = self.browser.work.is_some();
    }

    pub(super) fn mark_preset(&mut self) {
        if !self.browser.preset || self.reading.is_some() {
            return;
        }
        let Some(list) = self.browser.listing.clone() else { return };
        self.browser.preset = false;
        self.browser.search.clear();
        self.browser.category = None;
        self.browser.status = Status::All;
        let catalog = Catalog { list: &list, library: &self.library, places: &self.places, setup: None };
        let all: Vec<_> = (0..list.mods.len()).collect();
        let mut marks = Selection::default();
        self.browser.skipped = catalog.select_all(&mut marks, &all);
        let line = match marks.order.len() {
            0 if self.browser.skipped.iter().all(|(&n, _)| list.mods[n].status(&self.library) == Status::Installed) => {
                t!("preset-installed")
            }
            0 => t!("preset-nothing"),
            count => t!("preset-marked", count = count),
        };
        self.message = Some((Mark::Good, line));
        self.browser.marks = marks;
    }

    fn change_source(&mut self, ctx: &Context, repo: &Repo, remove: bool) {
        let mut saved = self.browser.saved.clone().unwrap_or_default();
        match remove {
            true => saved.remove(repo),
            false => saved.choose(repo),
        }
        self.message = None;
        if self.browser.saved.as_ref().is_none_or(|old| old.links != saved.links)
            && let Err(error) = saved.save(&self.paths.launcher)
        {
            self.message = Some((Mark::Caution, t!("sources-save-error", error = error.to_string())));
            return;
        }
        self.browser.link = saved.active();
        self.browser.saved = Some(saved);
        match Repo::parse(&self.browser.link) {
            Ok(next) => self.browser.load(ctx, next, self.paths.launcher.clone()),
            Err(_) => self.browser.reset(),
        }
    }

    pub(super) fn source_picker(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            let mut choice = None;
            if let Some(saved) = &self.browser.saved
                && !saved.links.is_empty()
            {
                let button =
                    widgets::button_sized(ui, Tone::Plain, t!("sources-saved-count", count = saved.links.len()), 15.);
                mods::popup(&button, |ui| {
                    ui.set_width(340.);
                    egui::ScrollArea::vertical().max_height(240.).show(ui, |ui| {
                        for link in &saved.links {
                            let name = link.trim_start_matches("https://github.com/");
                            if ui
                                .selectable_label(
                                    *link == self.browser.link,
                                    egui::RichText::new(name).font(theme::strong(16.)),
                                )
                                .clicked()
                            {
                                choice = Some(link.clone());
                                ui.close();
                            }
                        }
                    });
                    if widgets::button_sized(ui, Tone::Plain, t!("sources-add"), 15.).clicked() {
                        choice = Some(String::new());
                        ui.close();
                    }
                });
            }
            let picked = choice.is_some();
            if let Some(link) = choice {
                self.browser.link = link;
                self.browser.reset();
            }
            let field = egui::TextEdit::singleline(&mut self.browser.link)
                .hint_text("https://github.com/owner/repository")
                .font(theme::body(16.))
                .vertical_align(egui::Align::Center);
            let input = ui.add_sized([(ui.available_width() - 265.).max(140.), 32.], field);
            if input.changed() {
                self.message = None;
                self.browser.reset();
            }
            let parsed = Repo::parse(&self.browser.link);
            let known = parsed
                .as_ref()
                .is_ok_and(|repo| self.browser.saved.as_ref().is_some_and(|s| s.links.contains(&repo.link())));
            let label = match known {
                true => t!("refresh"),
                false => t!("add"),
            };
            let submit = widgets::button_sized(ui, Tone::Plain, label, 16.).clicked()
                || (input.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)));
            let pasted = input.changed() && ui.input(|i| i.events.iter().any(|e| matches!(e, egui::Event::Paste(_))));
            if picked && self.browser.link.is_empty() {
                input.request_focus();
                return;
            }
            let remove = known && widgets::button_sized(ui, Tone::Plain, t!("remove"), 15.).clicked();
            if submit || remove || picked || (pasted && parsed.is_ok()) {
                match parsed {
                    Ok(repo) => self.change_source(ui.ctx(), &repo, remove),
                    Err(error) => self.browser.notice = Some(error.to_string()),
                }
            }
        });
    }
}

impl App {
    pub(crate) fn find_requirement(&mut self, ctx: &Context, id: &str, req: &semver::VersionReq) {
        self.find_requirements(ctx, vec![(id.to_owned(), req.clone())], None);
    }

    pub(crate) fn find_requirements(
        &mut self,
        ctx: &Context,
        needs: sources::repair::Needs,
        local: Option<crate::mod_files::Found>,
    ) {
        if self.browser.setup {
            self.setup = None;
            self.browser.leave_setup();
        }
        self.page = crate::app::Page::Mods;
        let launcher = self.paths.launcher.clone();
        let saved = Saved::read(&config::read(&launcher).unwrap_or_default());
        self.message = None;
        self.browser.reset();
        self.browser.saved = Some(saved.clone());
        self.browser.link = saved.active();
        self.browser.repair = Some((needs.clone(), local));
        self.browser.work = Some(Job::start(ctx, move |progress| {
            sources::repair::find(&saved, &launcher, &needs, progress).map_err(|e| format!("{e:#}"))
        }));
    }

    pub(super) fn review_requirements(
        &mut self,
        needs: &[(String, semver::VersionReq)],
        local: Option<crate::mod_files::Found>,
    ) {
        let Some(list) = &self.browser.listing else { return };
        let roots: Vec<_> = list
            .mods
            .iter()
            .enumerate()
            .filter(|(_, e)| needs.iter().any(|(id, _)| *id == e.id))
            .map(|(i, _)| i)
            .collect();
        let Some(&first) = roots.first() else { return };
        self.browser.selected = first;
        let catalog = super::Catalog { list, library: &self.library, places: &self.places, setup: None };
        match catalog.resolve(roots) {
            Ok(marks) => {
                if let Some(found) = &local
                    && marks.order.iter().any(|&i| list.mods[i].id == found.id)
                {
                    self.message = Some((Mark::Caution, t!("sources-cycle")));
                    return;
                }
                self.browser.marks = marks;
                self.review_packages(local);
            }
            Err(reason) => self.message = Some((Mark::Caution, reason)),
        }
    }
}
