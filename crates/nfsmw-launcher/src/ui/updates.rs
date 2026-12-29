//! Whether there is a newer version.

use crate::i18n::t;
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
        widgets::title(ui, t!("updates"));
        ui.set_max_width(760.0);
        self.show_message(ui);
        let ctx = ui.ctx().clone();
        widgets::text(ui, self.build.label());
        ui.horizontal(|ui| {
            if !self.upgrade.busy()
                && self.checking.is_none()
                && widgets::button(ui, Tone::Main, t!("updates-look")).clicked()
            {
                self.check_updates(&ctx);
            }
            if let Some(Ok(Answer::Newer { page, .. } | Answer::Unknown { page })) = &self.answer
                && widgets::button(ui, Tone::Plain, t!("updates-open")).clicked()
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
                Some(Err(error)) => widgets::marked(ui, Mark::Bad, check_error(error)),
                Some(Ok(answer)) => told(ui, answer),
            }
            ui.add_enabled_ui(self.checking.is_none(), |ui| self.source_rows(ui));
        });
    }

    fn source_rows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, t!("updates-source"));
        match self.build.version {
            Some(_) => widgets::quiet(ui, format!("GitHub   /   {}   /   {}", self.repository, self.follow)),
            None => self.history_options(ui),
        }
        let help = t!("updates-privacy");
        if widgets::switch_row(ui, t!("updates-on-open"), help, self.own.check_updates) {
            self.own.check_updates = !self.own.check_updates;
            self.save_own(&ctx);
        }
    }

    fn history_options(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let field = |ui: &mut Ui, label: String, text: &mut String| {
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
        let changed = field(ui, t!("updates-repository"), &mut self.repository)
            | field(ui, t!("updates-branch"), &mut self.follow);
        widgets::quiet(ui, t!("updates-releases", branch = RELEASES));
        if changed && self.checking.is_none() {
            self.answer = None;
            self.upgrade.clear();
            let text = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
            (self.own.repository, self.own.follow) = (text(&self.repository), text(&self.follow));
            self.save_own(&ctx);
        }
    }
}

fn check_error(error: &str) -> String {
    match error {
        "" => t!("updates-check-stopped"),
        "This copy has no version information. Get a complete release to check for changes." => {
            t!("updates-no-version")
        }
        "There is no download yet." => t!("updates-no-release"),
        "the repository is written owner/name" => t!("updates-repo-format"),
        "that is not the name of a branch" => t!("updates-branch-format"),
        error => t!("updates-check-error", error = error),
    }
}

fn told(ui: &mut Ui, answer: &Answer) {
    match answer {
        Answer::Current => widgets::marked(ui, Mark::Good, t!("updates-current-branch")),
        Answer::Unknown { .. } => {
            let line = t!("updates-no-history");
            widgets::marked(ui, Mark::Caution, line);
        }
        Answer::Newer { count, changes, name, .. } => {
            widgets::marked(ui, Mark::Caution, t!("updates-ahead", name = name, count = *count));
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

enum Warning {
    Release(String),
    Install(String),
    Stopped,
    Handoff,
}

impl Warning {
    fn text(&self) -> String {
        let error = match self {
            Self::Release(error) => return check_error(error),
            Self::Install(error) => error.clone(),
            Self::Stopped => t!("updates-stopped"),
            Self::Handoff => t!("updates-close-before"),
        };
        t!("updates-failed", error = error)
    }
}

pub struct Upgrade {
    release: Option<Release>,
    previous: Option<String>,
    restored: bool,
    warning: Option<Warning>,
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
                        Err(e) => self.upgrade.warning = Some(Warning::Release(e)),
                    }
                    news.answer
                }
                None => Err(String::new()),
            });
        }
        let Some(result) = self.upgrade.job.as_ref().and_then(Job::poll) else { return };
        if self.upgrade.job.take().is_some_and(|job| job.progress.stopped()) {
            return;
        }
        let result = result
            .ok_or(Warning::Stopped)
            .and_then(|result| result.map_err(Warning::Install))
            .and_then(|prepared| prepared.handoff().map_err(|_| Warning::Handoff));
        match result {
            Ok(()) => {
                self.upgrade.restarting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            Err(warning) => self.upgrade.warning = Some(warning),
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
            widgets::marked(ui, Mark::Caution, t!("updates-restored"));
        }
        if let Some(job) = &self.upgrade.job {
            widgets::section(ui, t!("updates-installing"));
            let part = job.progress.part();
            let line = match part {
                Some(f) => t!("download-percent", percent = format!("{:.0}", 100. * f)),
                None => t!("updates-check-files"),
            };
            widgets::strong(ui, line);
            widgets::progress(ui, part);
            widgets::quiet(ui, t!("updates-restart"));
            if widgets::button_sized(ui, Tone::Plain, t!("cancel"), 16.).clicked() {
                job.progress.stop()
            }
            return;
        }
        if self.upgrade.restarting {
            widgets::strong(ui, t!("updates-restarting"));
            return;
        }
        if self.checking.is_some() {
            if home {
                widgets::quiet(ui, t!("updates-checking"));
            }
            return;
        }
        let newer = matches!(self.answer, Some(Ok(Answer::Newer { .. })));
        if home && !newer && self.upgrade.release.is_none() && self.upgrade.warning.is_none() {
            if self.answer.is_none()
                && self.build.version.is_some()
                && widgets::button_sized(ui, Tone::Plain, t!("updates-check"), 16.).clicked()
            {
                self.check_updates(ui.ctx());
            }
            if matches!(self.answer, Some(Ok(Answer::Current))) {
                widgets::quiet(ui, t!("updates-current"));
            }
            if let Some(Err(message)) = &self.answer {
                widgets::quiet(ui, check_error(message));
            }
            return;
        }
        if let Some(message) = &self.upgrade.warning {
            widgets::marked(ui, Mark::Caution, message.text());
        }
        let blocked = self.running.is_some() || self.adding.is_some() || self.browser.installing();
        if let Some(release) = self.upgrade.release.clone() {
            widgets::section(ui, t!("updates-download"));
            widgets::strong(
                ui,
                t!(
                    "updates-release-size",
                    version = &release.version,
                    size = format!("{:.1}", release.size as f64 / 1048576.)
                ),
            );
            if !blocked && widgets::button_sized(ui, Tone::Main, t!("update"), 20.).clicked() {
                self.start_update(ui.ctx(), Some(release));
            }
            widgets::quiet(ui, t!("updates-rollback-help"));
        }
        if newer && self.upgrade.release.is_none() && self.upgrade.warning.is_none() {
            widgets::quiet(ui, t!("updates-no-download"));
        }
        if !home
            && let Some(previous) = &self.upgrade.previous
            && !blocked
            && widgets::button_sized(ui, Tone::Plain, t!("updates-rollback", version = previous), 16.).clicked()
        {
            self.start_update(ui.ctx(), None);
        }
        if blocked && (self.upgrade.release.is_some() || self.upgrade.previous.is_some()) {
            widgets::quiet(ui, t!("updates-blocked"));
        }
        if home && let Some(Ok(Answer::Newer { changes, count, .. })) = &self.answer {
            widgets::section(ui, t!("updates-news"));
            for change in changes.iter().take(4) {
                change_line(ui, change);
            }
            if changes.is_empty() {
                widgets::quiet(ui, t!("updates-count", count = *count));
            }
            if widgets::button_sized(ui, Tone::Plain, t!("updates-all-changes"), 15.).clicked() {
                self.page = crate::app::Page::Updates;
            }
        }
    }
}
