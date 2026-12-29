//! Questions the launcher asks before it copies or removes something.

use crate::i18n::t;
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
                        widgets::quiet(ui, t!("checking-installed-versions"));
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
fn answer(ui: &mut Ui, tone: Tone, yes: impl AsRef<str>) -> Option<bool> {
    ui.add_space(10.0);
    let pressed = ui.horizontal(|ui| {
        let yes = widgets::button(ui, tone, yes).clicked().then_some(true);
        yes.or(widgets::button(ui, Tone::Plain, t!("cancel")).clicked().then_some(false))
    });
    pressed.inner
}

fn copy(ui: &mut Ui, into: &std::path::Path, discs: usize) -> Option<Reply> {
    widgets::title(ui, t!("copy-game"));
    widgets::text(ui, t!("copy-disc-count", count = discs, path = shown(&into.join(FOLDER))));
    widgets::quiet(ui, t!("copy-game-help"));
    answer(ui, Tone::Main, t!("copy")).map(|yes| if yes { Reply::Copy(into.to_path_buf()) } else { Reply::Close })
}

fn add(ui: &mut Ui, found: &[Found], library: &crate::library::Library) -> Option<Reply> {
    widgets::title(ui, t!("add-mod"));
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
                        widgets::marked(ui, Mark::Bad, crate::actions::operation_error(error));
                        return;
                    }
                }
            }
            if let Some(min) = &one.manifest.min_game
                && !one.manifest.supports_version(env!("CARGO_PKG_VERSION"))
            {
                widgets::marked(ui, Mark::Caution, t!("mod-min-game-blocked", version = min.to_string()));
            }
            if one.has_code {
                let line = t!("mod-code-warning");
                widgets::marked(ui, Mark::Caution, line);
            }
            let replacing = before.is_some();
            let label = match replacing {
                true => t!("replace"),
                false => t!("add"),
            };
            let needs = crate::sources::repair::missing(one, library);
            if !needs.is_empty() {
                widgets::quiet(ui, t!("mod-dependency-help"));
                ui.horizontal_wrapped(|ui| {
                    if widgets::button_sized(
                        ui,
                        Tone::Main,
                        match replacing {
                            true => t!("replace-with-dependencies"),
                            false => t!("add-with-dependencies"),
                        },
                        16.,
                    )
                    .clicked()
                    {
                        reply = Some(Reply::WithRequirements(one.clone(), needs));
                    }
                    if widgets::button_sized(
                        ui,
                        Tone::Plain,
                        match replacing {
                            true => t!("replace-only-mod"),
                            false => t!("add-only-mod"),
                        },
                        16.,
                    )
                    .clicked()
                    {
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
        widgets::quiet(ui, t!("mod-more-found", count = found.len() - 6));
    }
    reply.or(widgets::button(ui, Tone::Plain, t!("cancel")).clicked().then_some(Reply::Close))
}

fn import(ui: &mut Ui, incoming: &Incoming) -> Option<Reply> {
    widgets::title(ui, t!("import-settings"));
    widgets::text(ui, &incoming.name);
    let line = match incoming.changes {
        0 => t!("import-no-changes"),
        count => t!("import-count", count = count),
    };
    widgets::text(ui, line);
    widgets::quiet(ui, t!("import-preserve"));
    if incoming.changes == 0 {
        ui.add_space(10.0);
        return widgets::button(ui, Tone::Plain, t!("close")).clicked().then_some(Reply::Close);
    }
    answer(ui, Tone::Main, t!("import")).map(|yes| if yes { Reply::Import(incoming.clone()) } else { Reply::Close })
}

fn remove(ui: &mut Ui, name: &str, dir: &std::path::Path, linked_to: Option<&PathBuf>) -> Option<Reply> {
    widgets::title(ui, t!("remove-mod"));
    widgets::text(ui, name);
    match linked_to {
        Some(target) => {
            let line = t!("remove-link", path = shown(target));
            widgets::quiet(ui, line);
        }
        None => widgets::quiet(ui, t!("remove-folder", path = shown(dir))),
    }
    answer(ui, Tone::Danger, t!("remove")).map(|yes| if yes { Reply::Remove(dir.to_path_buf()) } else { Reply::Close })
}
