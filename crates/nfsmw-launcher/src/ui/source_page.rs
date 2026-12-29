//! Browse one immutable listing. The review and the worker share the same ordered requests.
mod list;
use super::pictures::{self, Gallery, Picture};
use crate::i18n::t;
mod repositories;
mod review;

use super::{
    theme,
    widgets::{self, Mark, Tone},
};
use crate::{
    app::{App, Page},
    job::{Job, take},
    sources::{
        self, Entry, Listing, Repo,
        batch::{Batch, Outcome},
        selection::{Catalog, Selection, Status},
    },
};
use eframe::egui::{self, ColorImage, Context, ScrollArea, TextureHandle, Ui};
use nfsmw_config::modding::catalog::Category;
use std::{
    collections::{BTreeMap, VecDeque},
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

#[derive(Default)]
pub struct Browser {
    pub open: bool,
    setup: bool,
    link: String,
    saved: Option<sources::saved::Saved>,
    notice: Option<String>,
    repair: Option<(sources::repair::Needs, Option<crate::mod_files::Found>)>,
    listing: Option<Arc<Listing>>,
    selected: usize,
    work: Option<Job<Result<Listing, String>>>,
    previews: Previews,
    search: String,
    category: Option<Category>,
    status: Status,
    marks: Selection,
    skipped: BTreeMap<usize, String>,
    confirm: Option<Arc<Batch>>,
    running: Option<(Arc<Batch>, Job<Outcome>)>,
    report: Option<Outcome>,
    closing: bool,
    /// Mark the whole list once it and the installed mods are read.
    preset: bool,
}

#[derive(Default)]
struct Previews {
    focus: Option<(usize, Instant)>,
    loading: Option<Job<Option<ColorImage>>>,
    cache: VecDeque<(usize, Option<TextureHandle>)>,
}

impl Previews {
    fn cancel(&mut self) {
        if let Some(job) = self.loading.take() {
            job.progress.stop();
        }
        self.focus = None;
    }

    fn show(&mut self, ui: &mut Ui, list: &Listing, n: usize, gallery: &mut Option<Gallery>) {
        if self.focus.is_none_or(|(index, _)| index != n) {
            self.cancel();
            self.focus = Some((n, Instant::now()));
        }
        let item = &list.mods[n];
        let Some(path) = item.first_picture() else { return };
        if let Some(answer) = self.loading.as_ref().and_then(Job::poll) {
            self.loading = None;
            let result = answer.flatten();
            self.cache.push_front((n, result.map(|p| ui.ctx().load_texture("Package preview", p, Default::default()))));
            self.cache.truncate(3);
        }
        if let Some((_, cached)) = self.cache.iter().find(|(index, _)| *index == n) {
            let Some(tex) = cached else {
                widgets::quiet(ui, t!("picture-unavailable"));
                return;
            };
            if pictures::thumbnail(ui, tex) {
                let paths =
                    std::iter::once(path).chain(item.previews.iter().map(String::as_str).filter(|p| *p != path));
                let images = paths.map(|p| Picture::Remote(list.snapshot.clone(), p.to_owned())).collect();
                *gallery = Some(Gallery::new(images, tex));
            }
            return;
        }
        widgets::quiet(ui, t!("picture-loading"));
        if self.loading.is_some() {
            return;
        }
        if self.focus.is_some_and(|(_, time)| time.elapsed() < Duration::from_millis(120)) {
            ui.ctx().request_repaint_after(Duration::from_millis(40));
            return;
        }
        let (snapshot, entry) = (list.snapshot.clone(), path.to_owned());
        self.loading = Some(Job::start(ui.ctx(), move |p| sources::picture(&snapshot, &entry, p).ok()));
    }
}

impl Browser {
    /// Drop the reasons told in the language before.
    pub fn forget_skipped(&mut self) {
        self.skipped.clear();
    }

    pub fn busy(&self) -> bool {
        self.work.is_some()
            || self.installing()
            || self.previews.focus.is_some_and(|(n, _)| {
                self.listing.as_ref().is_some_and(|list| list.mods[n].first_picture().is_some())
                    && !self.previews.cache.iter().any(|(i, _)| *i == n)
            })
    }

    pub fn installing(&self) -> bool {
        self.running.is_some()
    }

    pub fn reviewing(&self) -> bool {
        self.confirm.is_some()
    }

    pub fn show_progress(&self) -> bool {
        self.running.as_ref().is_some_and(|(batch, _)| batch.current() >= batch.requests.len() / 2)
    }

    pub fn back(&mut self) {
        if let Some((_, job)) = &self.running {
            job.progress.stop();
            return;
        }
        if self.confirm.take().is_some() {
            return;
        }
        self.open = false;
        self.stop_loading();
    }

    fn stop_loading(&mut self) {
        self.previews.cancel();
        self.repair = None;
        if let Some(job) = self.work.take() {
            job.progress.stop();
        }
    }

    fn reset(&mut self) {
        self.stop_loading();
        *self = Self {
            open: !self.setup,
            setup: self.setup,
            link: std::mem::take(&mut self.link),
            saved: self.saved.take(),
            ..Default::default()
        };
    }

    #[cfg(debug_assertions)]
    pub fn example(&mut self, path: &std::path::Path, repo: &str) -> anyhow::Result<()> {
        self.open = true;
        self.link = repo.to_owned();
        self.listing = Some(Arc::new(sources::example(path, Repo::parse(repo)?)?));
        Ok(())
    }
}

impl App {
    pub fn collect_sources(&mut self, ctx: &Context) {
        if self.setup.is_none() && self.browser.setup {
            self.browser.leave_setup();
        }
        if !self.browser.setup && (self.page != Page::Mods || !self.browser.open) {
            self.browser.stop_loading();
            self.browser.confirm = None;
        }
        if self.browser.setup && self.setup != Some(3) {
            self.browser.previews.cancel();
        }
        if self.browser.installing() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            self.browser.closing = true;
            self.browser.back();
        }
        self.collect_batch(ctx);
        self.mark_preset();
        let Some(result) = take(&mut self.browser.work) else { return };
        match result {
            Err(error) => self.browser.notice = Some(error),
            Ok(index) => {
                self.browser.link = index.snapshot.repo.link();
                self.browser.listing = Some(Arc::new(index));
                if let Some((needs, local)) = self.browser.repair.take() {
                    self.review_requirements(&needs, local);
                }
            }
        }
    }

    pub(super) fn sources(&mut self, ui: &mut Ui) {
        if self.browser.review(ui) {
            return;
        }
        ui.horizontal(|ui| {
            widgets::title(ui, t!("mod-sources"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button_sized(ui, Tone::Plain, t!("installed-mods"), 16.).clicked() {
                    self.browser.back();
                    self.message = None;
                }
            });
        });
        self.show_message(ui);
        self.source_picker(ui);
        self.source_list(ui);
    }

    pub(crate) fn source_list(&mut self, ui: &mut Ui) {
        let busy = self.browser.work.is_some() || self.adding.is_some();
        if let Some(job) = &self.browser.work {
            widgets::progress(ui, job.progress.part());
            if widgets::button_sized(ui, Tone::Plain, t!("cancel"), 15.).clicked() {
                self.browser.stop_loading();
            }
            return;
        }
        let Some(listing) = self.browser.listing.clone() else {
            let text = match self.browser.setup {
                true => t!("sources-unavailable"),
                false => self.browser.notice.as_deref().map_or_else(|| t!("sources-github-prompt"), source_error),
            };
            widgets::quiet(ui, text);
            return;
        };
        if listing.mods.is_empty() {
            widgets::quiet(ui, t!("sources-empty"));
            return;
        }
        if let Some(report) = &self.browser.report {
            widgets::marked(ui, Mark::of(report.failed.is_empty() && report.remaining == 0), report.summary());
        }
        ui.add_enabled_ui(!busy && self.reading.is_none() && self.looking.is_none(), |ui| {
            let library = Rc::clone(&self.library);
            let catalog = Catalog {
                list: &listing,
                library: &library,
                places: &self.places,
                setup: self.browser.setup.then_some(&self.setup_games),
            };
            let shown = self.browser.filters(ui, &catalog);
            let install = self.browser.controls(ui, &catalog, &shown);
            if install {
                self.review_marked();
                return;
            }
            ui.columns(2, |cols| {
                let catalog = Catalog {
                    list: &listing,
                    library: &library,
                    places: &self.places,
                    setup: self.browser.setup.then_some(&self.setup_games),
                };
                self.browser.rows(&mut cols[0], &catalog, &shown);
                let n = self.browser.selected;
                if shown.is_empty() {
                    self.browser.previews.cancel();
                    return;
                }
                ScrollArea::vertical().id_salt(("package", n)).show(&mut cols[1], |ui| {
                    ui.set_max_width(ui.available_width() - 14.);
                    self.package(ui, &listing, &listing.mods[n]);
                });
            });
        });
    }

    pub(crate) fn revisit_marks(&mut self) {
        let Some(list) = &self.browser.listing else { return };
        let catalog = Catalog { list, library: &self.library, places: &self.places, setup: Some(&self.setup_games) };
        self.browser.marks = catalog.available_marks(&self.browser.marks);
        self.browser.skipped.clear();
    }

    pub(crate) fn install_play_label(&self) -> Option<String> {
        let list = self.browser.listing.as_ref()?;
        let marked = &self.browser.marks.order;
        let count = marked.len();
        if count == 0 {
            return None;
        }
        let total = marked.iter().map(|&n| list.mods[n].size).sum();
        Some(t!("sources-install-play", count = count, size = size(total)))
    }

    pub(crate) fn review_marked(&mut self) {
        self.review_packages(None);
    }

    fn review_packages(&mut self, local: Option<crate::mod_files::Found>) {
        let Some(list) = &self.browser.listing else { return };
        let catalog = Catalog {
            list,
            library: &self.library,
            places: &self.places,
            setup: self.browser.setup.then_some(&self.setup_games),
        };
        match catalog.resolve(self.browser.marks.roots.clone()) {
            Ok(marks) if !marks.order.is_empty() => {
                let requests =
                    catalog.requests(&marks, &self.paths.mods(self.own.mods_dir.as_deref()), &self.paths.config);
                self.browser.marks = marks;
                let mut batch = Batch::new(requests);
                batch.local = local;
                self.browser.confirm = Some(Arc::new(batch));
                self.browser.previews.cancel();
                self.message = None;
            }
            Ok(_) => {}
            Err(reason) => self.message = Some((Mark::Caution, reason)),
        }
    }

    fn package(&mut self, ui: &mut Ui, list: &Listing, item: &Entry) {
        let library = Rc::clone(&self.library);
        let n = self.browser.selected;
        widgets::strong(ui, &item.name);
        widgets::quiet(ui, format!("{}   /   v{}   /   {}", category_name(item), item.version, size(item.size)));
        if let Some(reason) =
            self.browser.report.as_ref().and_then(|r| r.failed.get(&item.id)).or_else(|| self.browser.skipped.get(&n))
        {
            widgets::marked(ui, Mark::Caution, t!("sources-package-detail", error = reason));
        }
        if let Some(&parent) = self.browser.marks.needed_by.get(&n) {
            widgets::quiet(ui, t!("sources-needed-by", name = &list.mods[parent].name));
        }
        self.browser.previews.show(ui, list, n, &mut self.gallery);
        widgets::text(ui, &item.description);
        if item.blocked() {
            widgets::marked(ui, Mark::Caution, t!("sources-code-manual"));
        }
        let installed = item.installed(&library);
        let alternative = installed.is_none().then(|| item.alternative(&library)).flatten();
        if let Some(old) = installed.or(alternative) {
            let from = origin(old.source.as_deref());
            widgets::quiet(ui, t!("sources-installed-version", version = &old.row.version, from = from));
        }
        for other in &library.items {
            if !item.conflict(other) || alternative.is_some_and(|a| a.row.id == other.row.id) {
                continue;
            }
            let row = &other.row;
            widgets::marked(ui, Mark::Caution, t!("sources-conflict", name = &row.title));
            if widgets::button_sized(ui, Tone::Plain, t!("sources-turn-off", name = &row.title), 15.).clicked() {
                self.toggle_mod(ui.ctx(), &row.id);
            }
        }
        if let Some(min) = &item.min_game {
            widgets::quiet(ui, t!("sources-min-game", version = min.to_string()));
        }
        for (id, version) in &item.dependencies {
            let name = list
                .mods
                .iter()
                .find(|other| other.id == *id)
                .map(|e| e.name.as_str())
                .or_else(|| library.items.iter().find(|i| i.row.id == *id).map(|i| i.row.title.as_str()))
                .unwrap_or(id);
            let version = match version.as_str() {
                "*" => String::new(),
                _ => format!(" {version}"),
            };
            widgets::quiet(ui, t!("sources-dependency", name = name, version = version));
        }
        for id in item.installs.keys() {
            let game =
                nfsmw_config::modding::other_games::KNOWN.iter().find(|g| g.id == id).map_or(id.as_str(), |g| g.name);
            widgets::quiet(ui, t!("sources-game-files", game = game));
        }
        for feature in item.features() {
            widgets::quiet(ui, feature_requirement(feature));
        }
        widgets::quiet(ui, t!("sources-authors-license", authors = item.authors.join(", "), license = &item.license));
    }
}

fn source_error(error: &str) -> String {
    match error {
        "Use https://github.com/owner/repository" => t!("sources-repo-link"),
        "Use the repository link without a branch or file name" => t!("sources-repo-root"),
        "Could not find the required mods. Some sources are unavailable." => t!("sources-required-missing"),
        "No saved source offers all the required versions." => t!("sources-versions-missing"),
        error => t!("sources-error", error = error),
    }
}

fn category_name(item: &Entry) -> String {
    crate::i18n::tables::category(Category::parse(&item.category).unwrap_or_default())
}

fn origin(source: Option<&str>) -> String {
    source.map_or_else(|| t!("sources-local"), str::to_owned)
}

fn size(n: u64) -> String {
    match n {
        0..=1023 => t!("size-bytes", size = n),
        1024..=1048575 => t!("size-kib", size = decimal(n as f64 / 1024.)),
        _ => t!("size-mib", size = decimal(n as f64 / 1048576.)),
    }
}

/// One decimal place, after a comma in Russian.
fn decimal(value: f64) -> String {
    let text = format!("{value:.1}");
    match crate::i18n::current() {
        crate::i18n::Language::En => text,
        crate::i18n::Language::Ru => text.replace('.', ","),
    }
}

fn feature_requirement(feature: &str) -> String {
    match feature {
        "palmont" => t!("sources-needs-palmont"),
        id => t!("sources-feature", name = id.replace(['-', '_'], " ")),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn names_the_feature_and_where_to_turn_it_on() {
        assert_eq!(super::feature_requirement("palmont"), "Needs Palmont on the map. Turn it on under Game files.");
        assert_eq!(super::feature_requirement("extra-roads"), "Needs the extra roads feature.");
    }
}
