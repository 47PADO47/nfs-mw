//! Questions the launcher asks before it copies or removes something.

use std::path::PathBuf;

use eframe::egui::{Align2, Area, Color32, Frame, Id, Margin, Order, Stroke, Ui, vec2};

use super::theme::{self, SIGNAL};
use super::widgets::{self, Mark, Tone};
use crate::app::App;
use crate::exchange::Incoming;
use crate::import::FOLDER;
use crate::mod_files::Found;
use crate::paths::shown;

#[derive(Debug, Clone)]
pub enum Dialog {
    /// Copy the game from the discs to a new folder in this one.
    Copy(PathBuf),
    /// Add one of these mods.
    Add(Vec<Found>),
    /// Take away the mod with this name, in this folder; `Some` when it is a link that leads there.
    Remove { name: String, dir: PathBuf, linked_to: Option<PathBuf> },
    /// Take these settings over.
    Import(Incoming),
}

/// What the player answered.
enum Reply {
    Copy(PathBuf),
    Add(Found),
    WithRequirements(Found, crate::sources::repair::Needs),
    Remove(PathBuf),
    Import(Incoming),
    Close,
}

impl App {
    pub fn show_dialog(&mut self, ui: &mut Ui) {
        let Some(dialog) = &self.dialog else { return };
        let ctx = ui.ctx().clone();
        let whole = ctx.viewport_rect();
        ui.painter().rect_filled(whole, 0.0, Color32::from_black_alpha(170));
        let area = Area::new(Id::new("dialog")).order(Order::Foreground).anchor(Align2::CENTER_CENTER, vec2(0.0, 0.0));
        let frame = Frame::new()
            .fill(theme::INK)
            .stroke(Stroke::new(1.0, SIGNAL.gamma_multiply(0.7)))
            .inner_margin(Margin::same(24));
        let reply = area.show(&ctx, |ui| {
            frame.show(ui, |ui| {
                ui.set_width(560.0);
                widgets::hazard(ui);
                ui.add_space(6.0);
                match dialog {
                    Dialog::Copy(into) => copy(ui, into, self.discs.len()),
                    Dialog::Add(_) if self.reading.is_some() => {
                        widgets::quiet(ui, "Checking installed versions…");
                        None
                    }
                    Dialog::Add(found) => add(ui, found, &self.library),
                    Dialog::Remove { name, dir, linked_to } => remove(ui, name, dir, linked_to.as_ref()),
                    Dialog::Import(incoming) => import(ui, incoming),
                }
            })
        });
        let Some(reply) = reply.inner.inner else { return };
        self.dialog = None;
        match reply {
            Reply::Copy(into) => self.copy_discs(&ctx, into),
            Reply::Add(found) => self.add_mod(&ctx, found),
            Reply::WithRequirements(found, needs) => self.find_requirements(&ctx, needs, Some(found)),
            Reply::Remove(dir) => self.remove_mod(&ctx, dir),
            Reply::Import(incoming) => self.import_settings(&ctx, &incoming),
            Reply::Close => {}
        }
    }
}

/// The two buttons at the bottom. Gives `Some(true)` for yes.
fn answer(ui: &mut Ui, tone: Tone, yes: &str) -> Option<bool> {
    ui.add_space(10.0);
    let pressed = ui.horizontal(|ui| {
        let yes = widgets::button(ui, tone, yes).clicked().then_some(true);
        yes.or(widgets::button(ui, Tone::Plain, "Cancel").clicked().then_some(false))
    });
    pressed.inner
}

fn copy(ui: &mut Ui, into: &std::path::Path, discs: usize) -> Option<Reply> {
    widgets::title(ui, "Copy the game");
    let count = if discs == 1 { "one image".to_owned() } else { format!("{discs} images") };
    widgets::text(ui, format!("From {count} to {}.", shown(&into.join(FOLDER))));
    widgets::quiet(ui, "This takes a few gigabytes and some minutes. The images stay as they are.");
    answer(ui, Tone::Main, "Copy").map(|yes| if yes { Reply::Copy(into.to_path_buf()) } else { Reply::Close })
}

fn add(ui: &mut Ui, found: &[Found], library: &crate::library::Library) -> Option<Reply> {
    widgets::title(ui, "Add a mod");
    let mut reply = None;
    for (index, one) in found.iter().take(6).enumerate() {
        ui.push_id(index, |ui| {
            widgets::strong(ui, format!("{}  {}", one.name, one.version));
            if !one.about.is_empty() {
                widgets::quiet(ui, one.about.clone());
            }
            let before = library.items.iter().find(|item| item.row.id == one.id);
            if let Some(item) = before {
                match crate::versions::compare(&item.dir, one) {
                    Ok(message) => widgets::marked(ui, Mark::Caution, &message),
                    Err(error) => {
                        widgets::marked(ui, Mark::Bad, &error.to_string());
                        return;
                    }
                }
            }
            if let Some(min) = &one.manifest.min_game
                && !one.manifest.supports_version(env!("CARGO_PKG_VERSION"))
            {
                widgets::marked(ui, Mark::Caution, &format!("Needs game {min} or newer. It will not load yet."));
            }
            if one.has_code {
                let line = "This mod runs program code of its own on your PC. Add it only when you trust who made it.";
                widgets::marked(ui, Mark::Caution, line);
            }
            let label = if before.is_some() { "Replace" } else { "Add" };
            let needs = crate::sources::repair::missing(one, library);
            if !needs.is_empty() {
                widgets::quiet(ui, "Other mods are needed. Check Sources and review them before adding this copy.");
                ui.horizontal_wrapped(|ui| {
                    if widgets::button_sized(ui, Tone::Main, &format!("{label} with requirements"), 16.).clicked() {
                        reply = Some(Reply::WithRequirements(one.clone(), needs));
                    }
                    if widgets::button_sized(ui, Tone::Plain, &format!("{label} this mod only"), 16.).clicked() {
                        reply = Some(Reply::Add(one.clone()));
                    }
                });
                return;
            }
            if widgets::button(ui, Tone::Main, label).clicked() {
                reply = Some(Reply::Add(one.clone()));
            }
        });
        ui.add_space(6.0);
    }
    if found.len() > 6 {
        widgets::quiet(ui, format!("And {} more. Add them one folder at a time.", found.len() - 6));
    }
    reply.or(widgets::button(ui, Tone::Plain, "Cancel").clicked().then_some(Reply::Close))
}

fn import(ui: &mut Ui, incoming: &Incoming) -> Option<Reply> {
    widgets::title(ui, "Import settings");
    widgets::text(ui, &incoming.name);
    let line = match incoming.changes {
        0 => "The file is fine, and the same as what you have.".to_owned(),
        1 => "The file is fine. One setting changes.".to_owned(),
        count => format!("The file is fine. {count} settings change."),
    };
    widgets::text(ui, line);
    widgets::quiet(
        ui,
        "Your game folders and mods stay as they are. A copy of your settings is kept, and you can undo this.",
    );
    if incoming.changes == 0 {
        ui.add_space(10.0);
        return widgets::button(ui, Tone::Plain, "Close").clicked().then_some(Reply::Close);
    }
    answer(ui, Tone::Main, "Import").map(|yes| if yes { Reply::Import(incoming.clone()) } else { Reply::Close })
}

fn remove(ui: &mut Ui, name: &str, dir: &std::path::Path, linked_to: Option<&PathBuf>) -> Option<Reply> {
    widgets::title(ui, "Remove the mod");
    widgets::text(ui, name);
    match linked_to {
        Some(target) => {
            let line = format!("Only the link in your mods folder goes. The files stay in {}.", shown(target));
            widgets::quiet(ui, line);
        }
        None => widgets::quiet(ui, format!("The folder {} goes to the recycle bin.", shown(dir))),
    }
    answer(ui, Tone::Danger, "Remove").map(|yes| if yes { Reply::Remove(dir.to_path_buf()) } else { Reply::Close })
}
