//! Static links only. Looking at this page does not contact GitHub.
use super::{theme, widgets};
use crate::i18n::t;
use crate::updates::{Build, REPOSITORY};
use eframe::egui::{Align, Color32, Layout, RichText, ScrollArea, Sense, Ui, vec2};

const GREEN: Color32 = Color32::from_rgb(0x76, 0xB9, 0x00);
const RED: Color32 = Color32::from_rgb(0xED, 0x1C, 0x24);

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
            link(ui, "FenixUzb", "https://github.com/FenixUzb");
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
            ui.columns(2, |sides| {
                vendor(&mut sides[0], "NVIDIA", GREEN, t!("about-nvidia"), t!("about-nvidia-code"));
                vendor(&mut sides[1], "AMD", RED, t!("about-amd"), t!("about-amd-code"));
            });
            ui.add_space(4.0);
            link(ui, t!("about-graphics-licenses"), &format!("{repo}/blob/main/docs/windows-releases.md"));
        }
    });
}

/// The cards of the two makers are alike: the name, what the game uses, and whose code it holds.
fn vendor(ui: &mut Ui, name: &str, colour: Color32, uses: String, code: String) {
    // Two columns stretch their text to the full width; a card reads better without.
    let left = Layout::top_down(Align::Min);
    let inside = |ui: &mut Ui| {
        ui.set_min_height(112.0);
        ui.horizontal(|ui| {
            let (mark, _) = ui.allocate_exact_size(vec2(14.0, 22.0), Sense::hover());
            widgets::bar(ui.painter(), mark, colour);
            let name = widgets::slanted(ui, name, theme::display(23.0), theme::TEXT);
            let (rect, _) = ui.allocate_exact_size(name.size(), Sense::hover());
            ui.painter().galley(rect.min, name, theme::TEXT);
        });
        widgets::text(ui, uses);
        widgets::quiet(ui, code);
    };
    widgets::card(ui, |ui| ui.with_layout(left, inside));
}

fn link(ui: &mut Ui, label: impl Into<String>, url: &str) {
    if ui.link(RichText::new(label).font(theme::body(16.)).color(theme::SIGNAL)).clicked() {
        crate::actions::open(url);
    }
}
