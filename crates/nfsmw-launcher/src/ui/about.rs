//! Static links only. Looking at this page does not contact GitHub.
use super::{theme, widgets};
use crate::i18n::t;
use crate::updates::{Build, REPOSITORY};
use eframe::egui::{RichText, ScrollArea, Ui};

pub fn show(ui: &mut Ui, build: &Build) {
    widgets::title(ui, t!("about"));
    ui.set_max_width(ui.available_width().min(740.));
    let repo = format!("https://github.com/{REPOSITORY}");
    ui.visuals_mut().hyperlink_color = theme::SIGNAL;
    ScrollArea::vertical().show(ui, |ui| {
        widgets::card(ui, |ui| {
            widgets::strong(ui, "Most Wanted Remake");
            widgets::quiet(ui, build.label());
            link(ui, t!("about-project"), &repo);
        });
        widgets::section(ui, t!("about-contributors"));
        ui.horizontal_wrapped(|ui| {
            link(ui, "47PADO47", "https://github.com/47PADO47");
            link(ui, "meneerprins", "https://github.com/meneerprins");
            link(ui, t!("about-everyone"), &format!("{repo}/graphs/contributors"));
        });
        widgets::section(ui, t!("about-licenses"));
        ui.horizontal_wrapped(|ui| {
            for (name, file) in [
                ("MIT".to_owned(), "LICENSE-MIT"),
                ("Apache 2.0".to_owned(), "LICENSE-APACHE"),
                (t!("about-third-party"), "NOTICE"),
            ] {
                link(ui, name, &format!("{repo}/blob/main/{file}"));
            }
        });
        if cfg!(windows) {
            ui.add_space(6.0);
            widgets::text(ui, t!("about-nvidia"));
            widgets::quiet(ui, t!("about-nvidia-code"));
            link(ui, t!("about-graphics-licenses"), &format!("{repo}/blob/main/docs/windows-releases.md"));
        }
    });
}

fn link(ui: &mut Ui, label: impl Into<String>, url: &str) {
    if ui.link(RichText::new(label).font(theme::body(16.)).color(theme::SIGNAL)).clicked() {
        crate::actions::open(url);
    }
}
