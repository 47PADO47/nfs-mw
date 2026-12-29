//! One mod: what it is, its settings, what it needs, and which files it shares with others.

use super::pictures::{self, Gallery, Picture};
use crate::i18n::t;
use crate::i18n::tables;
use blackbox_modding::host::MenuKind;
use eframe::egui::{ScrollArea, Sense, Slider, Ui, Vec2};

use super::theme;
use super::widgets::{self, Mark, Tone};
use crate::actions::open;
use crate::app::App;
use crate::job::Job;
use crate::library::{Item, Library, Shown};
use crate::ui::dialog::Dialog;

impl App {
    pub fn show_mod(&mut self, ui: &mut Ui, library: &Library) {
        let chosen = self.mods.chosen.as_deref();
        let Some(at) = library.items.iter().position(|item| Some(item.row.id.as_str()) == chosen) else {
            widgets::quiet(ui, t!("mod-choose"));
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
            let details = &item.row.details;
            if !item.row.about.is_empty() {
                widgets::text(ui, &item.row.about);
            }
            if !details.authors.is_empty() {
                widgets::quiet(ui, t!("mod-authors", authors = &details.authors));
            }
            let timing = match item.row.live {
                true => t!("mod-live"),
                false => t!("mod-restart"),
            };
            widgets::quiet(
                ui,
                format!(
                    "v{}   /   {}   /   {}   /   {timing}",
                    item.row.version,
                    tables::category(item.row.category()),
                    inventory_size(details.inventory().size())
                ),
            );
            if let Some(repo) = &item.source {
                widgets::quiet(ui, t!("mod-source", repo = repo));
            }
            if library.language == crate::i18n::current() {
                self.requirements(ui, library, item);
            }
            self.picture(ui, item);
            if item.has_code {
                widgets::marked(ui, Mark::Off, t!("mod-runs-code"));
            }
            self.buttons(ui, library, at, item);
            if library.language == crate::i18n::current() {
                self.settings_of(ui, item);
            }
            shared(ui, library, item);
            inventory_ui(ui, item);
            if !details.changelog.is_empty() {
                widgets::section(ui, t!("mod-changelog"));
                widgets::text(ui, &details.changelog);
            }
            if !details.license.is_empty() {
                widgets::quiet(ui, t!("mod-license", license = &details.license));
            }
            if !details.credits.is_empty() {
                widgets::quiet(ui, &details.credits);
            }
            if let Some(url) = &details.homepage {
                ui.hyperlink_to(t!("mod-homepage"), url);
            }
            if let Some(previous) = &item.previous
                && widgets::button_sized(ui, Tone::Plain, t!("mod-restore"), 15.).clicked()
            {
                self.look_at_mod(ui.ctx(), previous.clone());
            }
            ui.add_space(18.);
            ui.separator();
            if widgets::button_sized(ui, Tone::Danger, t!("remove"), 15.0).clicked() {
                self.dialog = Some(Dialog::Remove {
                    name: item.row.title.clone(),
                    dir: item.dir.clone(),
                    linked_to: item.linked_to.clone(),
                });
            }
        });
    }

    fn buttons(&mut self, ui: &mut Ui, library: &Library, at: usize, item: &Item) {
        let ctx = ui.ctx().clone();
        ui.horizontal_wrapped(|ui| {
            let small = |ui: &mut Ui, label: String| widgets::button_sized(ui, Tone::Plain, label, 15.0).clicked();
            let last = library.items.len() - 1;
            if widgets::button_sized(
                ui,
                Tone::Main,
                if item.row.enabled { t!("turn-off") } else { t!("turn-on") },
                15.0,
            )
            .clicked()
            {
                self.toggle_mod(&ctx, &item.row.id);
            }
            if self.mods.grouped && library.changes.shadowed(&item.row.id) && at > 0 && small(ui, t!("mod-move-top")) {
                self.move_mod(&ctx, at, 0);
            }
            if self.mods.grouped && small(ui, t!("mod-change-order")) {
                self.mods.grouped = false;
                self.mods.category = None;
                self.mods.filter = Default::default();
                self.mods.search.clear();
            }
            if !self.mods.grouped && at > 0 && small(ui, t!("up")) {
                self.move_mod(&ctx, at, at - 1);
            }
            if !self.mods.grouped && at < last && small(ui, t!("down")) {
                self.move_mod(&ctx, at, at + 1);
            }
            if !self.mods.grouped && at > 0 && small(ui, t!("mod-to-top")) {
                self.move_mod(&ctx, at, 0);
            }
            if small(ui, t!("open-folder")) {
                open(&item.dir.display().to_string());
            }
        });
    }

    fn settings_of(&mut self, ui: &mut Ui, item: &Item) {
        if item.settings.is_empty() {
            return;
        }
        widgets::section(ui, t!("mod-settings"));
        let ctx = ui.ctx().clone();
        for shown in &item.settings {
            if let Some(value) = ui.push_id(&shown.setting.id, |ui| control(ui, shown)).inner {
                self.set_mod(&ctx, &item.row.id, &shown.setting, value);
            }
        }
    }

    fn picture(&mut self, ui: &mut Ui, item: &Item) {
        let Some(path) = item.pictures.first() else { return };
        if self.picture.as_ref().is_none_or(|(known, _)| known != path) {
            self.picture = Some((path.clone(), None));
            let path = path.clone();
            self.loading_picture = Some(Job::start(ui.ctx(), move |_| pictures::decode(&path)));
        }
        let Some((_, Some(texture))) = &self.picture else { return };
        if pictures::thumbnail(ui, texture) {
            self.gallery = Some(Gallery::new(item.pictures.iter().cloned().map(Picture::File).collect(), texture));
        }
    }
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
    let files = library.changes.of(&item.row.id);
    if files.is_empty() && !item.replaces {
        return;
    }
    widgets::section(ui, t!("mod-changes"));
    let cars = item.row.details.inventory().car_definitions;
    if item.row.loaded {
        if cars > 0 {
            widgets::text(ui, t!("mod-car-count", count = cars));
        }
        let replaced = files.iter().filter(|f| f.stock && f.shared_with.is_empty()).count();
        let added = files.iter().filter(|f| !f.stock && f.shared_with.is_empty()).count();
        if item.replaces {
            widgets::text(ui, t!("mod-replacements"));
        }
        let mut lines = Vec::new();
        if added > 0 && cars == 0 {
            lines.push(t!("mod-file-add", count = added));
        }
        if replaced > 0 {
            lines.push(t!("mod-file-replace", count = replaced));
        }
        if !files.is_empty() && !files.iter().any(|file| file.stock) {
            lines.push(t!("mod-no-replacements"));
        }
        if !lines.is_empty() {
            widgets::quiet(ui, lines.join(" "));
        }
    }
    let shared: Vec<_> = files.iter().filter(|f| !f.shared_with.is_empty()).collect();
    let show = |ui: &mut Ui| {
        for file in shared.iter().take(200) {
            ui.collapsing(crate::i18n::mod_reason::sharing(file), |ui| {
                widgets::quiet(ui, file.path.to_ascii_uppercase());
                for other in &file.shared_with {
                    widgets::quiet(ui, name(other));
                }
            });
        }
    };
    match shared.len() {
        0..=3 => show(ui),
        n => {
            ui.collapsing(t!("mod-files-shared", count = n), show);
        }
    }
    ui.allocate_space(Vec2::new(1.0, 10.0));
}

fn inventory_size(size: String) -> String {
    if crate::i18n::current() == crate::i18n::Language::En {
        return size;
    }
    let partial = size.starts_with("at least ");
    let amount = size.strip_prefix("at least ").unwrap_or(&size);
    let Some((value, unit)) = amount.split_once(' ') else { return size };
    let unit = match unit {
        "B" => "Б",
        "KiB" => "КиБ",
        "MiB" => "МиБ",
        "GiB" => "ГиБ",
        "TiB" => "ТиБ",
        _ => unit,
    };
    let size = format!("{} {unit}", value.replace('.', ","));
    match partial {
        true => t!("inventory-partial-size", size = size),
        false => size,
    }
}

fn inventory_kind(kind: &str) -> String {
    match kind {
        "Cars" => tables::category(nfsmw_config::modding::catalog::Category::Cars),
        "Texture files" => t!("inventory-textures"),
        "Audio files" => t!("inventory-audio"),
        "Replacement sets" => t!("inventory-replacements"),
        "World files" => t!("inventory-world"),
        "Race files" => t!("inventory-races"),
        "Interface files" => t!("inventory-interface"),
        "Car parts" => t!("inventory-car-parts"),
        "Effect files" => t!("inventory-effects"),
        _ => kind.to_owned(),
    }
}

fn inventory_ui(ui: &mut Ui, item: &Item) {
    let inventory = item.row.details.inventory();
    if inventory.groups.is_empty() {
        return;
    }
    widgets::section(ui, t!("mod-contents"));
    for (kind, names) in &inventory.groups {
        ui.collapsing(t!("category-count", name = inventory_kind(kind), count = names.len()), |ui| {
            for name in names.iter().take(200) {
                widgets::quiet(ui, name);
            }
            if names.len() > 200 {
                widgets::quiet(ui, t!("mod-more-files"));
            }
        });
    }
}
