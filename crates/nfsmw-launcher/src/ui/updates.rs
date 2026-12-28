//! Whether there is a newer version.

use crate::{
    job::Job,
    updater::{
        Release,
        transaction::{self, Prepared},
    },
};
use eframe::egui::{Context, ScrollArea, TextEdit, Ui, ViewportCommand, vec2};
use std::path::Path;

use super::theme::{self, SIGNAL};
use super::widgets::{self, Mark, Tone};
use crate::actions::open;
use crate::app::App;
use crate::updates::{Answer, Change, Kind, RELEASES};

impl App {
    pub fn show_updates(&mut self, ui: &mut Ui) {
        widgets::title(ui, "Updates");
        ui.set_max_width(760.0);
        self.show_message(ui);
        let ctx = ui.ctx().clone();
        widgets::text(ui, self.build.label());
        ui.horizontal(|ui| {
            if !self.upgrade.busy()
                && self.checking.is_none()
                && widgets::button(ui, Tone::Main, "Look for updates").clicked()
            {
                self.check_updates(&ctx);
            }
            if let Some(Ok(Answer::Newer { page, .. } | Answer::Unknown { page })) = &self.answer
                && widgets::button(ui, Tone::Plain, "Open the page").clicked()
            {
                open(page);
            }
        });
        if self.checking.is_some() {
            widgets::progress(ui, None);
        }
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            self.update_card(ui, false);
            if self.upgrade.busy() {
                return;
            }
            match &self.answer {
                None => {}
                Some(Err(error)) => widgets::marked(ui, Mark::Bad, error),
                Some(Ok(answer)) => told(ui, answer),
            }
            ui.add_enabled_ui(self.checking.is_none(), |ui| self.source_rows(ui));
            if cfg!(windows) {
                widgets::section(ui, "Notices");
                widgets::text(ui, "NVIDIA DLSS and NVIDIA Reflex via NVIDIA Streamline.");
                widgets::quiet(ui, "This software contains source code provided by NVIDIA Corporation.");
            }
        });
    }

    fn source_rows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, "Where it looks");
        match self.build.version {
            Some(_) => widgets::quiet(ui, format!("GitHub   /   {}   /   {}", self.repository, self.follow)),
            None => self.history_options(ui),
        }
        let help = "Only version information goes to GitHub. Downloads start when you choose Update.";
        if widgets::switch_row(ui, "Look each time the launcher opens", help, self.own.check_updates) {
            self.own.check_updates = !self.own.check_updates;
            self.save_own(&ctx);
        }
    }

    fn history_options(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let field = |ui: &mut Ui, label: &str, text: &mut String| {
            ui.horizontal(|ui| {
                ui.allocate_ui(vec2(150.0, 26.0), |ui| {
                    ui.set_min_width(150.0);
                    widgets::quiet(ui, label);
                });
                ui.add_sized(
                    vec2(320.0, 28.0),
                    TextEdit::singleline(text)
                        .font(theme::body(15.5))
                        .vertical_align(eframe::egui::Align::Center)
                        .char_limit(100),
                )
                .lost_focus()
            })
            .inner
        };
        let changed = field(ui, "GitHub repository", &mut self.repository) | field(ui, "Branch", &mut self.follow);
        widgets::quiet(ui, format!("Write \"{RELEASES}\" as the branch to follow finished releases only."));
        if changed && self.checking.is_none() {
            self.answer = None;
            self.upgrade.clear();
            let text = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
            (self.own.repository, self.own.follow) = (text(&self.repository), text(&self.follow));
            self.save_own(&ctx);
        }
    }
}

fn told(ui: &mut Ui, answer: &Answer) {
    match answer {
        Answer::Current => widgets::marked(ui, Mark::Good, "No newer changes on this branch."),
        Answer::Unknown { .. } => {
            let line = "There is no change history for this version.";
            widgets::marked(ui, Mark::Caution, line);
        }
        Answer::Newer { count, changes, name, .. } => {
            widgets::marked(ui, Mark::Caution, &format!("{name} is {count} changes ahead of yours."));
            for kind in [Kind::New, Kind::Fixed, Kind::Faster, Kind::Other] {
                list(ui, kind, changes);
            }
        }
    }
}

fn list(ui: &mut Ui, kind: Kind, changes: &[Change]) {
    let own: Vec<&Change> = changes.iter().filter(|change| change.kind == kind).collect();
    if own.is_empty() {
        return;
    }
    widgets::section(ui, kind.label());
    for change in own.iter().take(14) {
        change_line(ui, change);
    }
}

fn change_line(ui: &mut Ui, change: &Change) {
    ui.horizontal_top(|ui| {
        let (dot, _) = ui.allocate_exact_size(vec2(12.0, 20.0), eframe::egui::Sense::hover());
        ui.painter().circle_filled(dot.center(), 2.5, SIGNAL);
        widgets::text(ui, change.text.clone());
    });
}

pub struct Upgrade {
    release: Option<Release>,
    previous: Option<String>,
    restored: bool,
    warning: Option<String>,
    job: Option<Job<Result<Prepared, String>>>,
    restarting: bool,
}

impl Upgrade {
    pub fn new(root: &Path) -> Self {
        Self {
            release: None,
            previous: transaction::previous(root),
            restored: transaction::restored(root),
            warning: None,
            job: None,
            restarting: false,
        }
    }
    pub fn clear(&mut self) {
        self.warning = None;
        self.release = None;
    }
    pub fn show_progress(&self) -> bool {
        self.job.as_ref().and_then(|job| job.progress.part()).is_some_and(|part| part >= 0.4)
    }

    pub fn busy(&self) -> bool {
        self.job.is_some() || self.restarting
    }
}

impl App {
    pub fn collect_update(&mut self, ctx: &Context) {
        if let Some(result) = self.checking.as_ref().and_then(Job::poll) {
            self.checking = None;
            self.answer = Some(match result {
                Some(news) => {
                    match news.release {
                        Ok(offer) => self.upgrade.release = offer,
                        Err(e) => self.upgrade.warning = Some(e),
                    }
                    news.answer
                }
                None => Err("The update check stopped. Try again.".into()),
            });
        }
        let Some(result) = self.upgrade.job.as_ref().and_then(Job::poll) else { return };
        if self.upgrade.job.take().is_some_and(|job| job.progress.stopped()) {
            return;
        }
        let result = result.unwrap_or_else(|| Err("Update stopped.".into())).and_then(|prepared| {
            prepared.handoff().map_err(|_| "Close the game and any other launcher window, then try again.".to_string())
        });
        match result {
            Ok(()) => {
                self.upgrade.restarting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Err(error) => {
                self.upgrade.warning = Some(format!("Update failed. Your current version is unchanged. {error}"))
            }
        }
    }

    fn start_update(&mut self, ctx: &Context, release: Option<Release>) {
        if self.running.is_some() || self.upgrade.busy() || self.browser.installing() || self.adding.is_some() {
            return;
        }
        let root = self.paths.build.clone();
        self.upgrade.warning = None;
        self.upgrade.restored = false;
        self.upgrade.job = Some(Job::start(ctx, move |progress| {
            match release {
                Some(release) => release.download(&root, progress),
                None => transaction::restore(&root),
            }
            .map_err(|e| e.to_string())
        }));
    }

    pub(super) fn update_card(&mut self, ui: &mut Ui, home: bool) {
        if self.upgrade.restored {
            widgets::marked(ui, Mark::Caution, "The update could not finish. Your previous version was restored.");
        }
        if let Some(job) = &self.upgrade.job {
            widgets::section(ui, "Updating game and launcher");
            let part = job.progress.part();
            let line = match part {
                Some(f) => format!("Downloading   /   {:.0}%", 100. * f),
                None => "Checking files and keeping your current version…".into(),
            };
            widgets::strong(ui, line);
            widgets::progress(ui, part);
            widgets::quiet(ui, "The launcher will restart when the update is ready.");
            if widgets::button_sized(ui, Tone::Plain, "Cancel", 16.).clicked() {
                job.progress.stop()
            }
            return;
        }
        if self.upgrade.restarting {
            widgets::strong(ui, "Restarting…");
            return;
        }
        if self.checking.is_some() {
            if home {
                widgets::quiet(ui, "Checking for updates…");
            }
            return;
        }
        let newer = matches!(self.answer, Some(Ok(Answer::Newer { .. })));
        if home && !newer && self.upgrade.release.is_none() && self.upgrade.warning.is_none() {
            if self.answer.is_none()
                && self.build.version.is_some()
                && widgets::button_sized(ui, Tone::Plain, "Check for updates", 16.).clicked()
            {
                self.check_updates(ui.ctx());
            }
            if matches!(self.answer, Some(Ok(Answer::Current))) {
                widgets::quiet(ui, "You’re up to date.");
            }
            if let Some(Err(message)) = &self.answer {
                widgets::quiet(ui, message);
            }
            return;
        }
        if let Some(message) = &self.upgrade.warning {
            widgets::marked(ui, Mark::Caution, message);
        }
        let blocked = self.running.is_some() || self.adding.is_some() || self.browser.installing();
        if let Some(release) = self.upgrade.release.clone() {
            widgets::section(ui, "Game and launcher update");
            widgets::strong(ui, format!("Version {}   /   {:.1} MiB", release.version, release.size as f64 / 1048576.));
            if !blocked && widgets::button_sized(ui, Tone::Main, "Update", 20.).clicked() {
                self.start_update(ui.ctx(), Some(release));
            }
            widgets::quiet(ui, "The launcher will restart. You can go back to your current version under Updates.");
        }
        if newer && self.upgrade.release.is_none() && self.upgrade.warning.is_none() {
            widgets::quiet(ui, "No new download yet. You can keep playing.");
        }
        if !home
            && let Some(previous) = &self.upgrade.previous
            && !blocked
            && widgets::button_sized(ui, Tone::Plain, &format!("Go back to version {previous}"), 16.).clicked()
        {
            self.start_update(ui.ctx(), None);
        }
        if blocked && (self.upgrade.release.is_some() || self.upgrade.previous.is_some()) {
            widgets::quiet(ui, "Close the game and finish installing mods before updating.");
        }
        if home && let Some(Ok(Answer::Newer { changes, count, .. })) = &self.answer {
            widgets::section(ui, "What’s new");
            for change in changes.iter().take(4) {
                change_line(ui, change);
            }
            if changes.is_empty() {
                widgets::quiet(ui, format!("{count} changes since your version."));
            }
            if widgets::button_sized(ui, Tone::Plain, "All changes", 15.).clicked() {
                self.page = crate::app::Page::Updates;
            }
        }
    }
}
