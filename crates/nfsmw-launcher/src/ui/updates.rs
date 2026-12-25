//! Whether there is a newer version.

use eframe::egui::{ScrollArea, TextEdit, Ui, vec2};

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
        let version = self
            .build
            .short()
            .map_or("This build does not say its version.".to_owned(), |short| format!("You have version {short}."));
        widgets::text(ui, version);
        ui.horizontal(|ui| {
            if self.checking.is_none() && widgets::button(ui, Tone::Main, "Look for updates").clicked() {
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
            match &self.answer {
                None => {}
                Some(Err(error)) => widgets::marked(ui, Mark::Bad, error),
                Some(Ok(answer)) => told(ui, answer),
            }
            self.source_rows(ui);
        });
    }

    fn source_rows(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, "Where it looks");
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
        if changed {
            let text = |text: &str| Some(text.trim().to_owned()).filter(|text| !text.is_empty());
            (self.own.repository, self.own.follow) = (text(&self.repository), text(&self.follow));
            self.save_own(&ctx);
        }
        let help = "It asks GitHub for the changes after this version. The question holds the version and nothing about you or your \
                    PC. Nothing is downloaded or installed.";
        if widgets::switch_row(ui, "Look each time the launcher opens", help, self.own.check_updates) {
            self.own.check_updates = !self.own.check_updates;
            self.save_own(&ctx);
        }
    }
}

fn told(ui: &mut Ui, answer: &Answer) {
    match answer {
        Answer::Current => widgets::marked(ui, Mark::Good, "This is the newest version."),
        Answer::Unknown { .. } => {
            let line = "This version was made from work that is not published there, so it cannot be compared.";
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
        ui.horizontal_top(|ui| {
            let (dot, _) = ui.allocate_exact_size(vec2(12.0, 20.0), eframe::egui::Sense::hover());
            ui.painter().circle_filled(dot.center(), 2.5, SIGNAL);
            widgets::text(ui, change.text.clone());
        });
    }
}
