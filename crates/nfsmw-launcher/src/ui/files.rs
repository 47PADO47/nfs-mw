//! Which copy of the game to play from, copying one from disc images, and the other games.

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
        widgets::title(ui, "Game files");
        ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(760.0);
            self.show_message(ui);
            self.game_choice(ui);
            ui.add_space(8.);
            widgets::section(ui, "Xbox 360 imports");
            widgets::quiet(ui, "Add vinyls, world textures, skies and movies from your own Xbox 360 USA disc image.");
            if widgets::button(ui, Tone::Plain, "Manage Xbox imports").clicked() {
                self.xbox.open = true;
                self.message = None;
            }
            self.other_games(ui);
        });
    }

    /// The game itself: what is chosen, what was found, and the ways to choose another.
    pub fn game_choice(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        widgets::section(ui, "Need for Speed: Most Wanted (2005), PC");
        widgets::quiet(
            ui,
            "The remake plays from your own copy of the game. It reads the files and never changes them.",
        );
        if let Some(job) = &self.importing {
            widgets::strong(ui, "Copying the game from your discs");
            widgets::progress(ui, job.progress.part());
            if widgets::button(ui, Tone::Plain, "Stop").clicked() {
                job.progress.stop();
            }
            return;
        }
        if let Some(by) = &self.game_fixed_by {
            let line = format!("{by} says where the game is, and wins over a choice made here.");
            widgets::marked(ui, Mark::Caution, &line);
        }
        let mut copies: Vec<Install> = self.game.iter().cloned().collect();
        copies.extend(self.found.iter().filter(|found| self.game_dir() != Some(found.dir.as_path())).cloned());
        for install in copies.iter().take(6) {
            let chosen = self.game_dir() == Some(install.dir.as_path());
            if install_row(ui, install, chosen) && !chosen {
                self.use_game(&ctx, &install.dir);
            }
        }
        if self.game.is_none() && self.game_fixed_by.is_none() && !copies.is_empty() {
            widgets::strong(ui, "Press the copy you want to play from, or pick another folder.");
        }
        if self.searching.is_some() {
            widgets::quiet(ui, "Looking for the game on your disks");
            widgets::progress(ui, None);
        } else if copies.is_empty() {
            widgets::marked(ui, Mark::Caution, "No copy of the game was found. Show where it is:");
        }
        ui.horizontal(|ui| {
            let tone = if copies.is_empty() { Tone::Main } else { Tone::Plain };
            if widgets::button(ui, tone, "Pick a folder").clicked() {
                self.pick(&ctx, Pick::Game);
            }
            if widgets::button(ui, Tone::Plain, "Copy from disc images").clicked() {
                self.pick(&ctx, Pick::Discs);
            }
        });
        widgets::quiet(ui, "Use .iso files made from your own PC discs here. Copying from PC discs is experimental.");
    }

    /// The games that add something when the player has them.
    pub fn other_games(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        ui.add_space(8.0);
        let setup = self.setup.is_some();
        if setup {
            widgets::text(ui, "Choose which games to include when selecting mods. You can play without them.");
        }
        if !setup {
            widgets::section(ui, "Other games, if you have them");
        }
        for (at, place) in self.places.clone().iter().enumerate() {
            ui.push_id(at, |ui| {
                widgets::card(ui, |ui| {
                    widgets::strong(ui, place.game.name);
                    let carbon = place.game.id == "nfsc";
                    widgets::quiet(
                        ui,
                        match carbon {
                            true => "Adds its city, Palmont, to the map. Some mods use its files too.",
                            false => "Some mods take cars and scenery from it.",
                        },
                    );
                    match (place.found(), place.missing) {
                        (Some(dir), _) => {
                            let how = if place.source == Source::Beside { " (found beside the game)" } else { "" };
                            widgets::marked(ui, Mark::Good, &format!("{}{how}", shown(dir)));
                        }
                        (None, Some(missing)) => {
                            let line = format!("{} is not this game: {missing} is missing.", shown(&place.dir));
                            widgets::marked(ui, Mark::Bad, &line);
                        }
                        (None, None) => widgets::marked(ui, Mark::Off, "Not chosen. The game plays fine without it."),
                    }
                    ui.horizontal(|ui| {
                        if widgets::button_sized(ui, Tone::Plain, "Pick a folder", 15.0).clicked() {
                            self.pick(&ctx, Pick::Other(at));
                        }
                        if setup {
                            let mut checked = place.found().is_some() && self.setup_games.selected(place.game.id);
                            let label = match carbon {
                                true => "Include Carbon mods and Palmont",
                                false => "Include mods for this game",
                            };
                            let tick = eframe::egui::Checkbox::new(
                                &mut checked,
                                eframe::egui::RichText::new(label).font(theme::strong(16.)),
                            );
                            if ui.add_enabled(place.found().is_some(), tick).changed() {
                                if let Err(e) = self.setup_games.set(&self.paths.launcher, place.game.id, checked) {
                                    self.message = Some((Mark::Caution, format!("Could not save your choice. {e}")));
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
                        if carbon && place.found().is_some() && widgets::switch_row(ui, "Palmont on the map", "", on) {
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
        ui.painter().text(at, eframe::egui::Align2::RIGHT_TOP, "IN USE", theme::strong(13.0), SIGNAL);
    }
    response.on_hover_cursor(eframe::egui::CursorIcon::PointingHand).clicked()
}
