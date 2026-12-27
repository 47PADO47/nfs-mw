//! Game files → Xbox 360 imports. Each pack is an independent, removable mod.

use eframe::egui::{self, Context, ScrollArea, Ui, ViewportCommand};
use std::path::PathBuf;

use super::{
    dialog::Dialog,
    widgets::{self, Mark, Tone},
};
use crate::{
    app::{App, Pick},
    job::{Job, take},
    xbox::{self, Part},
};

#[derive(Default)]
pub struct Artwork {
    pub open: bool,
    image: Option<PathBuf>,
    pub checking: Option<Job<Result<PathBuf, String>>>,
    pub installing: Option<Part>,
    closing: bool,
}

impl App {
    pub fn check_xbox(&mut self, ctx: &Context, path: PathBuf) {
        self.message = None;
        self.xbox.image = None;
        self.xbox.checking =
            Some(Job::start(ctx, move |_| xbox::check(&path).map(|()| path).map_err(|error| format!("{error:#}"))));
    }

    pub fn collect_xbox(&mut self, ctx: &Context) {
        if let Some(result) = take(&mut self.xbox.checking) {
            match result {
                Ok(path) => self.xbox.image = Some(path),
                Err(message) => self.message = Some((Mark::Bad, message)),
            }
        }
        if self.xbox.installing.is_none() {
            return;
        }
        let Some(job) = &self.adding else {
            self.xbox.installing = None;
            if std::mem::take(&mut self.xbox.closing) {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            return;
        };
        // Finish dropping the staging directory before the app exits.
        if ctx.input(|i| i.viewport().close_requested()) {
            job.progress.stop();
            self.xbox.closing = true;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
    }

    fn import_art(&mut self, ctx: &Context, part: Part) {
        let Some(image) = self.xbox.image.clone() else { return };
        let Some(pc) = self.game_dir().map(ToOwned::to_owned) else { return };
        let mods = self.paths.mods(self.own.mods_dir.as_deref());
        self.message = None;
        self.xbox.installing = Some(part);
        self.adding = Some(Job::start(ctx, move |p| match xbox::install(&image, &pc, &mods, part, p) {
            Ok(()) => Ok(crate::app::Done::Added(part.id().into())),
            Err(_) if p.stopped() => Ok(crate::app::Done::Cancelled),
            Err(error) => Err(format!("{error:#}")),
        }));
    }

    pub fn show_xbox(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            widgets::title(ui, "Xbox 360 imports");
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(self.xbox.installing.is_none(), |ui| {
                    if widgets::button_sized(ui, Tone::Plain, "Back to game files", 15.).clicked() {
                        self.xbox.open = false;
                        self.message = None;
                    }
                });
            });
        });
        ScrollArea::vertical().id_salt("xbox").auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(760.);
            self.show_message(ui);
            widgets::section(ui, "Your disc");
            widgets::text(ui, "Choose or drop the ISO of your own Most Wanted (2005) Xbox 360 USA disc.");
            widgets::quiet(ui, "The PC game is still required. Your disc image and PC files stay unchanged.");
            ui.add_space(6.);
            ui.horizontal(|ui| {
                let busy = self.adding.is_some() || self.xbox.checking.is_some();
                ui.add_enabled_ui(!busy, |ui| {
                    let (tone, label) = match self.xbox.image.is_some() {
                        true => (Tone::Plain, "Change ISO"),
                        false => (Tone::Main, "Choose ISO"),
                    };
                    if widgets::button(ui, tone, label).clicked() {
                        self.pick(ui.ctx(), Pick::Xbox);
                    }
                });
                if let Some(path) = &self.xbox.image {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    widgets::marked(ui, Mark::Good, &format!("USA edition verified  ·  {name}"));
                }
                if self.xbox.checking.is_some() {
                    widgets::quiet(ui, "Checking the disc…");
                }
            });
            ui.add_space(10.);
            widgets::section(ui, "Local mods");
            if !self.is_ready() {
                widgets::marked(ui, Mark::Caution, "Choose your PC game folder in Game files first.");
            }
            if self.running.is_some() {
                widgets::marked(ui, Mark::Caution, "Close the game before changing mods.");
            }
            for part in [Part::Vinyls, Part::World, Part::Movies] {
                ui.push_id(part.id(), |ui| widgets::card(ui, |ui| self.art_card(ui, part)));
                ui.add_space(6.);
            }
            widgets::quiet(
                ui,
                "Higher-priority artwork and custom PC movies keep their place. Manage these imports under Mods.",
            );
            widgets::quiet(ui, "These files are for your own use. The mod packager excludes them.");
        });
    }

    fn art_card(&mut self, ui: &mut Ui, part: Part) {
        let (label, detail, cost) = match part {
            Part::Vinyls => {
                ("Car vinyls", "1,024 × 1,024 vinyls and masks for 43 cars", "1.15 GB  ·  About 1–3 minutes")
            }
            Part::World => ("World and sky", "72 scenery textures and 8 sky images", "41 MB  ·  A few seconds"),
            Part::Movies => (
                "Movies",
                "27 films in 720p and 5 tutorials in 576p on Windows",
                "1.17 GB  ·  A few seconds on SSD  ·  26 movies with optional 5.1 audio",
            ),
        };
        ui.horizontal(|ui| {
            ui.vertical(|ui| {
                ui.set_width((ui.available_width() - 175.).max(230.));
                widgets::strong(ui, label);
                widgets::text(ui, detail);
                widgets::quiet(ui, cost);
            });
            if self.xbox.installing == Some(part) {
                return;
            }
            let ready =
                self.adding.is_none() && self.reading.is_none() && self.running.is_none() && self.importing.is_none();
            ui.add_enabled_ui(ready, |ui| {
                if let Some(item) = self.library.items.iter().find(|m| m.row.id == part.id()) {
                    ui.vertical(|ui| {
                        let state = match item.row.loaded {
                            true => "Installed",
                            false => "Installed · Off",
                        };
                        widgets::marked(ui, Mark::of(item.row.loaded), state);
                        if widgets::button_sized(ui, Tone::Plain, "Remove", 15.).clicked() {
                            self.dialog = Some(Dialog::Remove {
                                name: item.row.title.clone(),
                                dir: item.dir.clone(),
                                linked_to: item.linked_to.clone(),
                            });
                        }
                    });
                    return;
                }
                ui.add_enabled_ui(self.is_ready() && self.xbox.image.is_some(), |ui| {
                    if widgets::button(ui, Tone::Main, "Import").clicked() {
                        self.import_art(ui.ctx(), part);
                    }
                });
            });
        });
        if self.xbox.installing == Some(part)
            && let Some(job) = &self.adding
        {
            let fraction = job.progress.part();
            widgets::progress(ui, fraction);
            ui.horizontal(|ui| {
                if job.progress.stopped() {
                    widgets::quiet(ui, "Cancelling…");
                    return;
                }
                let done = fraction.unwrap_or_default() * 100.;
                widgets::strong(ui, format!("Importing  {done:.0}%"));
                if widgets::button_sized(ui, Tone::Plain, "Cancel", 15.).clicked() {
                    job.progress.stop();
                }
            });
        }
    }
}
