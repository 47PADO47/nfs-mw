//! Which copy of the game to play from, copying one from disc images, and the other games.

use crate::i18n::t;
use eframe::egui::{ScrollArea, Sense, Stroke, Ui, vec2};
use nfsmw_config::modding::other_games::Source;

use super::theme::{self, QUIET, SIGNAL, TEXT};
use super::widgets::{self, Mark, Tone};
use crate::app::{App, Pick};
use crate::choices;
use crate::game_files::Install;
use crate::paths::shown;

impl App {
    pub fn show_files(&mut self, ui: &mut Ui) {
        widgets::title(ui, t!("game-files"));
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(760.0);
            self.show_message(ui);
            self.game_choice(ui);
            ui.add_space(8.);
            widgets::section(ui, t!("xbox-imports"));
            widgets::quiet(ui, t!("xbox-imports-help"));
            if widgets::button(ui, Tone::Plain, t!("xbox-manage")).clicked() {
                self.xbox.open = true;
                self.message = None;
            }
            self.other_games(ui);
        });
    }

    /// The game itself: what is chosen, what was found, and the ways to choose another.
    pub fn game_choice(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, t!("files-pc-edition"));
        widgets::quiet(ui, t!("files-pc-read-only"));
        if let Some(job) = &self.importing {
            widgets::strong(ui, t!("files-copying"));
            widgets::progress(ui, job.progress.part());
            if widgets::button(ui, Tone::Plain, t!("stop")).clicked() {
                job.progress.stop();
            }
            return;
        }
        let mut copies: Vec<Install> = self.game.iter().cloned().collect();
        copies.extend(self.found.iter().filter(|found| self.game_dir() != Some(found.dir.as_path())).cloned());
        for install in copies.iter().take(6) {
            let chosen = self.game_dir() == Some(install.dir.as_path());
            if install_row(ui, install, chosen) && !chosen {
                self.use_game(&ctx, &install.dir);
            }
        }
        if self.game.is_none() && !copies.is_empty() {
            widgets::strong(ui, t!("files-pick-copy"));
        }
        if self.searching.is_some() {
            widgets::quiet(ui, t!("files-search"));
            widgets::progress(ui, None);
        } else if copies.is_empty() {
            widgets::marked(ui, Mark::Caution, t!("files-not-found"));
        }
        ui.horizontal_wrapped(|ui| {
            let tone = if copies.is_empty() { Tone::Main } else { Tone::Plain };
            if widgets::button(ui, tone, t!("pick-folder")).clicked() {
                self.pick(&ctx, Pick::Game);
            }
            if widgets::button(ui, Tone::Plain, t!("files-copy-images")).clicked() {
                self.pick(&ctx, Pick::Discs);
            }
        });
        widgets::quiet(ui, t!("files-copy-help"));
    }

    /// The games that add something when the player has them.
    pub fn other_games(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.add_space(8.0);
        let setup = self.setup.is_some();
        if setup {
            widgets::text(ui, t!("files-other-select"));
        }
        if !setup {
            widgets::section(ui, t!("files-other"));
        }
        for (at, place) in self.places.clone().iter().enumerate() {
            ui.push_id(at, |ui| {
                widgets::card(ui, |ui| {
                    widgets::strong(ui, place.game.name);
                    let carbon = place.game.id == "nfsc";
                    widgets::quiet(
                        ui,
                        match carbon {
                            true => t!("files-other-carbon"),
                            false => t!("files-other-mods"),
                        },
                    );
                    match (place.found(), place.missing) {
                        (Some(dir), _) => {
                            let path = match place.source {
                                Source::Beside => t!("files-found-beside", path = shown(dir)),
                                _ => shown(dir),
                            };
                            widgets::marked(ui, Mark::Good, path);
                        }
                        (None, Some(missing)) => {
                            let line = t!("files-other-missing", path = shown(&place.dir), file = missing);
                            widgets::marked(ui, Mark::Bad, &line);
                        }
                        (None, None) => widgets::marked(ui, Mark::Off, t!("files-other-unset")),
                    }
                    ui.horizontal_wrapped(|ui| {
                        if widgets::button_sized(ui, Tone::Plain, t!("pick-folder"), 15.0).clicked() {
                            self.pick(&ctx, Pick::Other(at));
                        }
                        if setup {
                            let mut checked = place.found().is_some() && self.setup_games.selected(place.game.id);
                            let label = match carbon {
                                true => t!("files-include-carbon"),
                                false => t!("files-include-mods"),
                            };
                            let tick = eframe::egui::Checkbox::new(
                                &mut checked,
                                eframe::egui::RichText::new(label).font(theme::strong(16.)),
                            );
                            if ui.add_enabled(place.found().is_some(), tick).changed() {
                                if let Err(e) = self.setup_games.set(&self.paths.launcher, place.game.id, checked) {
                                    self.message =
                                        Some((Mark::Caution, t!("files-save-choice", error = e.to_string())));
                                    return;
                                }
                                if carbon {
                                    self.join_carbon(checked);
                                    self.reload(&ctx);
                                }
                            }
                            return;
                        }
                        let on = choices::carbon_on(&self.config);
                        if carbon && place.found().is_some() && widgets::switch_row(ui, t!("files-palmont"), "", on) {
                            self.join_carbon(!on);
                            self.reload(&ctx);
                        }
                    });
                });
            });
        }
    }
}

/// One copy of the game. Gives whether it was pressed.
fn install_row(ui: &mut Ui, install: &Install, chosen: bool) -> bool {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::click());
    let lit = response.hovered() || response.has_focus();
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, if lit { SIGNAL.gamma_multiply(0.16) } else { theme::raised() });
    let edge = match (chosen, response.has_focus()) {
        (_, true) => TEXT,
        (true, _) => SIGNAL,
        _ => theme::rule(),
    };
    painter.rect_stroke(rect, 0.0, Stroke::new(1.2, edge), eframe::egui::StrokeKind::Inside);
    let mark = if install.is_ready() { Mark::Good } else { Mark::Bad };
    mark.paint(painter, rect.left_center() + vec2(24.0, 0.0));
    let width = rect.width() - 150.0;
    let left = rect.left_center() + vec2(48.0, 0.0);
    widgets::line(ui, left - vec2(0.0, 11.0), width, &shown(&install.dir), theme::strong(16.0), TEXT);
    widgets::line(ui, left + vec2(0.0, 11.0), rect.width() - 64.0, &install.told(), theme::body(14.0), QUIET);
    if chosen {
        let at = rect.right_top() + vec2(-14.0, 10.0);
        ui.painter().text(at, eframe::egui::Align2::RIGHT_TOP, t!("files-in-use"), theme::strong(13.0), SIGNAL);
    }
    response.on_hover_text(install.told()).on_hover_cursor(eframe::egui::CursorIcon::PointingHand).clicked()
}
