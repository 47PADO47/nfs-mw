//! One mod: what it is, its settings, what it needs, and which files it shares with others.

use std::collections::BTreeMap;
use std::path::Path;

use blackbox_modding::host::MenuKind;
use eframe::egui::{ColorImage, Context, Rect, ScrollArea, Sense, Slider, Ui, Vec2, pos2};

use super::theme;
use super::widgets::{self, Mark, Tone};
use crate::actions::open;
use crate::app::App;
use crate::job::Job;
use crate::library::{Item, Library, Shown};
use crate::ui::dialog::Dialog;

/// The largest side a picture is kept at.
const PICTURE: u32 = 1280;

impl App {
    pub fn show_mod(&mut self, ui: &mut Ui, library: &Library) {
        let chosen = self.mods.chosen.as_deref();
        let Some(at) = library.items.iter().position(|item| Some(item.row.id.as_str()) == chosen) else {
            widgets::quiet(ui, "Choose a mod to see what it does.");
            return;
        };
        let item = &library.items[at];
        ScrollArea::vertical().id_salt(&item.row.id).auto_shrink([false, false]).show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 14.0);
            let title = widgets::slanted(ui, &item.row.title, theme::display(28.0), theme::TEXT);
            match title.size().x <= ui.available_width() {
                true => {
                    let (rect, _) = ui.allocate_exact_size(title.size(), Sense::hover());
                    ui.painter().galley(rect.min, title, theme::TEXT);
                }
                false => drop(ui.label(eframe::egui::RichText::new(&item.row.title).font(theme::display(24.0)))),
            }
            let by = if item.authors.is_empty() { String::new() } else { format!(" by {}", item.authors) };
            widgets::quiet(ui, format!("Version {}{by}", item.row.version));
            self.picture(ui, item);
            if !item.row.about.is_empty() {
                widgets::text(ui, item.row.about.clone());
            }
            let (line, wrong) = super::mods::standing(item);
            if wrong {
                widgets::marked(ui, Mark::Bad, &format!("It does not load: {line}."));
            }
            if item.has_code {
                widgets::marked(ui, Mark::Off, "It runs program code of its own.");
            }
            self.buttons(ui, library, at, item);
            self.settings_of(ui, item);
            if !item.needs.is_empty() {
                widgets::section(ui, "Works with");
                for need in &item.needs {
                    widgets::marked(ui, Mark::of(need.met), &need.text);
                }
            }
            shared(ui, library, item);
        });
    }

    fn buttons(&mut self, ui: &mut Ui, library: &Library, at: usize, item: &Item) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            let small = |ui: &mut Ui, label: &str| widgets::button_sized(ui, Tone::Plain, label, 15.0).clicked();
            let last = library.items.len() - 1;
            if widgets::button_sized(ui, Tone::Main, if item.row.enabled { "Turn off" } else { "Turn on" }, 15.0)
                .clicked()
            {
                self.toggle_mod(&ctx, &item.row.id);
            }
            if at > 0 && small(ui, "Up") {
                self.move_mod(&ctx, at, at - 1);
            }
            if at < last && small(ui, "Down") {
                self.move_mod(&ctx, at, at + 1);
            }
            if at > 0 && small(ui, "To the top") {
                self.move_mod(&ctx, at, 0);
            }
            if small(ui, "Open folder") {
                open(&item.dir.display().to_string());
            }
            if widgets::button_sized(ui, Tone::Danger, "Remove", 15.0).clicked() {
                self.dialog = Some(Dialog::Remove {
                    name: item.row.title.clone(),
                    dir: item.dir.clone(),
                    linked_to: item.linked_to.clone(),
                });
            }
        });
    }

    fn settings_of(&mut self, ui: &mut Ui, item: &Item) {
        if item.settings.is_empty() {
            return;
        }
        widgets::section(ui, "Its settings");
        let ctx = ui.ctx().clone();
        for shown in &item.settings {
            if let Some(value) = ui.push_id(&shown.setting.id, |ui| control(ui, shown)).inner {
                self.set_mod(&ctx, &item.row.id, &shown.setting, value);
            }
        }
    }

    fn picture(&mut self, ui: &mut Ui, item: &Item) {
        let Some(path) = &item.picture else { return };
        if self.picture.as_ref().is_none_or(|(known, _)| known != path) {
            self.picture = Some((path.clone(), None));
            self.loading_picture = Some(load(ui.ctx(), path));
        }
        let Some((_, Some(texture))) = &self.picture else { return };
        let size = texture.size_vec2();
        let size = size * (ui.available_width() / size.x).min(240.0 / size.y);
        let (rect, _) = ui.allocate_exact_size(size, Sense::hover());
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        ui.painter().image(texture.id(), rect, uv, eframe::egui::Color32::WHITE);
    }
}

/// Read a mod's picture on a thread. One that is broken or enormous is left out.
fn load(ctx: &Context, path: &Path) -> Job<Option<ColorImage>> {
    let path = path.to_path_buf();
    Job::start(ctx, move |_| {
        let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
        let mut limits = image::Limits::default();
        (limits.max_image_width, limits.max_image_height) = (Some(12_000), Some(12_000));
        reader.limits(limits);
        let picture = reader.decode().ok()?;
        let picture =
            if picture.width().max(picture.height()) > PICTURE { picture.thumbnail(PICTURE, PICTURE) } else { picture };
        let picture = picture.to_rgba8();
        let size = [picture.width() as usize, picture.height() as usize];
        Some(ColorImage::from_rgba_unmultiplied(size, picture.as_raw()))
    })
}

/// The control a setting's kind has. Gives the value it was set to.
fn control(ui: &mut Ui, shown: &Shown) -> Option<f32> {
    let setting = &shown.setting;
    if setting.kind == MenuKind::Toggle {
        let on = shown.value >= 0.5;
        return widgets::switch_row(ui, &setting.label, &setting.help, on).then(|| f32::from(u8::from(!on)));
    }
    widgets::strong(ui, setting.label.clone());
    let changed = match &setting.kind {
        MenuKind::List { choices } => {
            let pressed = widgets::choices(ui, choices.iter().map(String::as_str), Some(shown.value as usize));
            pressed.map(|at| at as f32)
        }
        MenuKind::Slider { min, max, step } => {
            // While it is dragged the value is the window's; it is saved when it is let go.
            let id = ui.id().with("value");
            let mut value = ui.data(|data| data.get_temp(id)).unwrap_or(shown.value);
            let response = ui.add(Slider::new(&mut value, *min..=*max).step_by(f64::from(*step)));
            let done = response.drag_stopped() || (response.changed() && !response.dragged());
            ui.data_mut(|data| match response.dragged() {
                true => drop(data.insert_temp(id, value)),
                false => drop(data.remove_temp::<f32>(id)),
            });
            (done && value != shown.value).then_some(value)
        }
        MenuKind::Toggle | MenuKind::Button => None,
    };
    if !setting.help.is_empty() {
        widgets::quiet(ui, setting.help.clone());
    }
    changed
}

/// The files this mod and others both ship: whose the game uses.
fn shared(ui: &mut Ui, library: &Library, item: &Item) {
    let name = |id: &str| {
        library.items.iter().find(|item| item.row.id == id).map_or(id, |item| item.row.title.as_str()).to_owned()
    };
    let (mut loses, mut wins): (BTreeMap<String, usize>, BTreeMap<String, usize>) = Default::default();
    let files = library.changes.of(&item.row.id);
    for file in &files {
        if let Some(other) = &file.loses_to {
            *loses.entry(name(other)).or_default() += 1;
        }
        for other in &file.wins_over {
            *wins.entry(name(other)).or_default() += 1;
        }
    }
    if files.is_empty() && !item.replaces {
        return;
    }
    let replaced = files.iter().filter(|file| file.stock && file.loses_to.is_none()).count();
    widgets::section(ui, "What it changes");
    let count = |count: usize| if count == 1 { "1 file".to_owned() } else { format!("{count} files") };
    if item.replaces {
        widgets::text(ui, "Puts its own models or textures in the place of the game's.");
    }
    if !files.is_empty() {
        let whose = match replaced {
            0 => "none in place of the game's".to_owned(),
            replaced if replaced == files.len() => "in place of the game's".to_owned(),
            replaced => format!("{replaced} in place of the game's"),
        };
        widgets::text(ui, format!("{}, {whose}.", count(files.len())));
    }
    for (other, files) in loses {
        widgets::marked(
            ui,
            Mark::Caution,
            &format!("{other} is above it and wins: {}. Move this one up to turn that round.", count(files)),
        );
    }
    for (other, files) in wins {
        widgets::marked(ui, Mark::Good, &format!("Wins over {other}: {}.", count(files)));
    }
    ui.allocate_space(Vec2::new(1.0, 10.0));
}
