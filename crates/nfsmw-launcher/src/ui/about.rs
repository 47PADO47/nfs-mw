//! Static links only. Looking at this page does not contact GitHub.
use super::{theme, widgets};
use crate::updates::{Build, REPOSITORY};
use eframe::egui::{RichText, ScrollArea, Ui};

pub fn show(ui: &mut Ui, build: &Build) {
    widgets::title(ui, "About");
    ui.set_max_width(ui.available_width().min(740.));
    let repo = format!("https://github.com/{REPOSITORY}");
    ui.visuals_mut().hyperlink_color = theme::SIGNAL;
    ScrollArea::vertical().show(ui, |ui| {
        widgets::card(ui, |ui| {
            widgets::strong(ui, "Most Wanted Remake");
            widgets::quiet(ui, build.label());
            link(ui, "View the project on GitHub", &repo);
        });
        widgets::section(ui, "Contributors");
        ui.horizontal_wrapped(|ui| {
            link(ui, "47PADO47", "https://github.com/47PADO47");
            link(ui, "meneerprins", "https://github.com/meneerprins");
            link(ui, "and everyone who contributed", &format!("{repo}/graphs/contributors"));
        });
        widgets::section(ui, "Licenses and credits");
        ui.horizontal_wrapped(|ui| {
            for (name, file) in
                [("MIT", "LICENSE-MIT"), ("Apache 2.0", "LICENSE-APACHE"), ("Third-party credits", "NOTICE")]
            {
                link(ui, name, &format!("{repo}/blob/main/{file}"));
            }
        });
        if cfg!(windows) {
            ui.add_space(6.0);
            widgets::text(ui, "NVIDIA DLSS and NVIDIA Reflex via NVIDIA Streamline.");
            widgets::quiet(ui, "This software contains source code provided by NVIDIA Corporation.");
            link(ui, "Graphics licenses and notices", &format!("{repo}/blob/main/docs/windows-releases.md"));
        }
    });
}

fn link(ui: &mut Ui, label: &str, url: &str) {
    if ui.link(RichText::new(label).font(theme::body(16.)).color(theme::SIGNAL)).clicked() {
        crate::actions::open(url);
    }
}
