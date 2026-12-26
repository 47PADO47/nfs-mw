//! Manual refresh and installation of a selected repository's content mods.

use super::{
    theme,
    widgets::{self, Mark, Tone},
};
use crate::{
    app::{App, Done},
    config,
    job::{Job, take},
    sources::{self, Entry, Install, Listing, Repo},
};
use eframe::egui::{self, ColorImage, Context, ScrollArea, TextureHandle, Ui};
use std::{rc::Rc, sync::Arc};

const KEY: &str = "mods_repository";

enum Answer {
    Index(Listing),
    Picture(ColorImage),
}

#[derive(Default)]
pub struct Browser {
    pub open: bool,
    pub link: String,
    listing: Option<Arc<Listing>>,
    selected: usize,
    work: Option<Job<Result<Answer, String>>>,
    picture: Option<TextureHandle>,
    confirm: Option<Install>,
}

impl Browser {
    pub fn busy(&self) -> bool {
        self.work.is_some()
    }

    fn reset(&mut self) {
        self.listing = None;
        self.confirm = None;
        self.picture = None;
        self.selected = 0;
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
        let Some(result) = take(&mut self.browser.work) else {
            return;
        };
        match result {
            Err(error) => self.message = Some((Mark::Bad, error)),
            Ok(Answer::Picture(p)) => {
                self.browser.picture = Some(ctx.load_texture("Package preview", p, Default::default()))
            }
            Ok(Answer::Index(index)) => {
                self.browser.reset();
                let link = format!("https://github.com/{}", index.snapshot.repo.slug);
                if let Err(e) = config::set(&self.paths.launcher, KEY, Some(toml::Value::String(link.clone()))) {
                    self.message = Some((Mark::Caution, format!("Could not remember the source. {e}")));
                }
                self.browser.link = link;
                self.browser.listing = Some(Arc::new(index));
            }
        }
    }

    pub(super) fn sources(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            widgets::title(ui, "Mod sources");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if widgets::button_sized(ui, Tone::Plain, "Installed mods", 16.).clicked() {
                    self.browser.open = false;
                }
            });
        });
        self.show_message(ui);
        let busy = self.browser.busy() || self.adding.is_some();
        ui.add_enabled_ui(!busy, |ui| {
            ui.horizontal(|ui| {
                let field = egui::TextEdit::singleline(&mut self.browser.link)
                    .hint_text("https://github.com/owner/repository")
                    .font(super::theme::body(16.))
                    .vertical_align(egui::Align::Center);
                if ui.add_sized([ui.available_width() - 150., 32.], field).changed() {
                    self.browser.reset();
                }
                if widgets::button(ui, Tone::Main, "Refresh").clicked() {
                    self.refresh_source(ui.ctx());
                }
            });
        });
        let progress =
            self.browser.work.as_ref().map(|j| &j.progress).or_else(|| self.adding.as_ref().map(|j| &j.progress));
        if let Some(progress) = progress {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            widgets::progress(ui, progress.part());
            if widgets::button_sized(ui, Tone::Plain, "Cancel", 15.).clicked() {
                progress.stop();
            }
        }
        let Some(listing) = self.browser.listing.clone() else {
            widgets::quiet(
                ui,
                "Paste a public GitHub repository link and press Refresh. Only content mods can be installed from a source.",
            );
            return;
        };
        if listing.mods.is_empty() {
            widgets::quiet(ui, "No mods listed.");
            return;
        }
        widgets::quiet(ui, format!("{}   /   {} mods", listing.snapshot.repo.slug, listing.mods.len()));
        let library = Rc::clone(&self.library);
        ui.add_enabled_ui(!busy && self.reading.is_none(), |ui| {
            ui.columns(2, |cols| {
                ScrollArea::vertical().id_salt("packages").show(&mut cols[0], |ui| {
                    for (n, item) in listing.mods.iter().enumerate() {
                        let installed = library.items.iter().find(|i| i.row.id == item.id);
                        let status = match installed.or_else(|| item.alternative(&library)) {
                            Some(i) if item.comparison(&i.row.version).is_some_and(|o| o.is_gt()) => "Update",
                            Some(_) => "Installed",
                            None => "",
                        };
                        ui.push_id(n, |ui| {
                            let (rect, response) = ui
                                .allocate_exact_size(egui::vec2(ui.available_width() - 14., 42.), egui::Sense::click());
                            super::mods::row_background(ui, &response, self.browser.selected == n);
                            let left = rect.left_center() + egui::vec2(16., 0.);
                            let font = theme::strong(16.);
                            let width = rect.width() - 32.;
                            let note = if status.is_empty() { 0. } else { 82. };
                            widgets::line(ui, left, width - note, &item.name, font, theme::TEXT);
                            if note > 0. {
                                widgets::line(
                                    ui,
                                    left + egui::vec2(width - note + 8., 0.),
                                    note,
                                    status,
                                    theme::body(14.5),
                                    theme::QUIET,
                                );
                            }
                            if response.clicked() || response.gained_focus() {
                                self.browser.selected = n;
                                self.browser.picture = None;
                                self.browser.confirm = None;
                                self.message = None;
                            }
                        });
                    }
                });
                let item = &listing.mods[self.browser.selected];
                ScrollArea::vertical().id_salt(("package", &item.id)).show(&mut cols[1], |ui| {
                    ui.set_max_width(ui.available_width() - 14.);
                    self.package(ui, &listing, item);
                });
            });
        });
    }

    fn refresh_source(&mut self, ctx: &Context) {
        self.message = None;
        self.browser.reset();
        let repo = match Repo::parse(&self.browser.link) {
            Ok(repo) => repo,
            Err(e) => {
                self.message = Some((Mark::Bad, e.to_string()));
                return;
            }
        };
        self.browser.work = Some(Job::start(ctx, move |progress| {
            sources::refresh(repo, progress).map(Answer::Index).map_err(|e| format!("{e:#}"))
        }));
    }

    fn package(&mut self, ui: &mut Ui, list: &Listing, item: &Entry) {
        let library = Rc::clone(&self.library);
        let installed = library.items.iter().find(|i| i.row.id == item.id);
        widgets::section(ui, &item.name);
        widgets::text(ui, &item.description);
        widgets::quiet(ui, format!("By {}   /   {}", item.authors.join(", "), item.license));
        widgets::quiet(ui, format!("v{}   /   {}   /   {}", item.version, item.category_name(), size(item.size)));
        if let Some(min) = &item.min_game {
            widgets::quiet(ui, format!("Needs game {min} or newer"));
        }
        for (id, version) in &item.dependencies {
            let name = library
                .items
                .iter()
                .find(|i| i.row.id == *id)
                .map(|i| i.row.title.as_str())
                .or_else(|| list.mods.iter().find(|other| other.id == *id).map(|e| e.name.as_str()))
                .filter(|name| *name != id)
                .unwrap_or("another mod");
            widgets::quiet(ui, format!("Needs {name} {version}"));
        }
        for id in item.installs.keys() {
            let game = nfsmw_config::modding::other_games::KNOWN
                .iter()
                .find(|g| g.id == id)
                .map_or("another game", |g| g.name);
            widgets::quiet(ui, format!("Uses files from {game}"));
        }
        if !item.requires.is_empty() {
            widgets::quiet(ui, "Requires game features. Installed mods shows whether this build supports them.");
        }
        if item.blocked() {
            widgets::marked(ui, Mark::Caution, "Contains program code, install by hand.");
            return;
        }
        if let Some(tex) = &self.browser.picture {
            let size = tex.size_vec2();
            ui.image((tex.id(), size * (ui.available_width() / size.x).min(180. / size.y)));
        }
        if self.browser.picture.is_none()
            && item.preview.is_some()
            && widgets::button_sized(ui, Tone::Plain, "Show preview", 15.).clicked()
        {
            let (snapshot, entry) = (list.snapshot.clone(), item.clone());
            self.browser.work = Some(Job::start(ui.ctx(), move |p| {
                sources::picture(&snapshot, &entry, p).map(Answer::Picture).map_err(|e| format!("{e:#}"))
            }));
        }
        let alternative = installed.is_none().then(|| item.alternative(&library)).flatten();
        let mut blocked = false;
        for other in &library.items {
            let row = &other.row;
            if !row.enabled
                || !item.conflicts_with(&row.id, &row.version)
                || alternative.is_some_and(|old| old.row.id == row.id)
            {
                continue;
            }
            blocked = true;
            let name = match row.title == row.id {
                true => "the conflicting mod",
                false => &row.title,
            };
            widgets::marked(ui, Mark::Caution, &format!("Cannot run alongside {name}."));
            if widgets::button_sized(ui, Tone::Plain, &format!("Turn off {name}"), 15.).clicked() {
                self.browser.confirm = None;
                self.toggle_mod(ui.ctx(), &row.id);
            }
        }
        if blocked {
            return;
        }
        if let Some(old) = alternative {
            widgets::text(ui, "You already have this mod from another source.");
            widgets::quiet(ui, format!("Installed v{}. The old copy and its settings will be kept.", old.row.version));
        }
        if let Some(i) = installed {
            let from = i.source.as_deref().unwrap_or("a local folder or ZIP");
            widgets::quiet(ui, format!("Installed v{} from {from}", i.row.version));
        }
        if let Some(ask) = &self.browser.confirm {
            let from = &ask.snapshot.repo.slug;
            let prompt = match &ask.previous {
                Some((v, origin)) => format!(
                    "Replace v{v} from {} with v{} from {from}? A backup will be kept.",
                    origin.as_deref().unwrap_or("a local folder or ZIP"),
                    item.version
                ),
                None if ask.alternative.is_some() => format!(
                    "Replace {} with v{} from {from}? The old copy will be switched off. The new one keeps its on/off choice.",
                    item.name, item.version
                ),
                None => format!("Install {} from {from}? Only install mods from authors you trust.", item.name),
            };
            widgets::marked(ui, Mark::Caution, &prompt);
            ui.horizontal(|ui| {
                if widgets::button_sized(ui, Tone::Main, "Confirm", 16.).clicked()
                    && let Some(request) = self.browser.confirm.take()
                {
                    self.message = None;
                    self.adding = Some(Job::start(ui.ctx(), move |p| {
                        sources::install(&request, p)
                            .map(|_| Done::Added(request.entry.id))
                            .map_err(|e| format!("{e:#}"))
                    }));
                }
                if widgets::button_sized(ui, Tone::Plain, "Cancel", 16.).clicked() {
                    self.browser.confirm = None;
                }
            });
            return;
        }
        let label = match installed {
            Some(i) if item.comparison(&i.row.version).is_some_and(|o| o.is_gt()) => "Update",
            Some(_) => "Replace",
            None if alternative.is_some() => "Replace",
            None => "Install",
        };
        if widgets::button(ui, Tone::Main, label).clicked() {
            let root = installed
                .and_then(|i| i.dir.parent())
                .map(std::path::Path::to_owned)
                .unwrap_or_else(|| self.paths.mods(self.own.mods_dir.as_deref()));
            let previous = installed.map(|i| (i.row.version.clone(), i.source.clone()));
            let alternative = alternative.map(|old| sources::Alternative::new(self.paths.config.clone(), old));
            self.browser.confirm =
                Some(Install { snapshot: list.snapshot.clone(), entry: item.clone(), root, previous, alternative });
        }
    }
}

fn size(n: u64) -> String {
    match n {
        0..=1023 => format!("{n} B"),
        1024..=1048575 => format!("{:.1} KiB", n as f64 / 1024.),
        _ => format!("{:.1} MiB", n as f64 / 1048576.),
    }
}
