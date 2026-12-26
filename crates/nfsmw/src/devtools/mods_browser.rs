//! Filters and details for the Mods panel.
use super::{Ask, Asked, Entry, Row, State, View, kit};
use nfsmw_config::modding::catalog::{self, Category, Filter};

#[derive(Default)]
pub(super) struct Filters {
    pub category: Option<Category>,
    pub status: Filter,
}

impl Filters {
    fn show(&mut self, ui: &mut egui::Ui, rows: &[Row]) {
        let categories = Category::choices(rows.iter());
        let mut selected = categories.iter().position(|(cat, _)| *cat == self.category).unwrap_or_default();
        let indices: Vec<_> = (0..categories.len()).collect();
        kit::pick_named(
            ui,
            "Category",
            &mut selected,
            &indices,
            0,
            |i| categories[*i].1.clone(),
            "Show one kind of mod. Counts include switched-off mods.",
        );
        self.category = categories[selected].0;
        kit::pick_named(
            ui,
            "Show",
            &mut self.status,
            &Filter::ALL,
            Filter::All,
            |f| f.label().to_owned(),
            "Problems shows mods that failed to load. Needs restart shows mods that cannot switch live.",
        );
    }
}

const STUCK: &str = "Not running";

/// Where a mod stands: in the list's groups, and in a few words beside its switch.
pub(super) fn standing(row: &Row) -> (&'static str, String) {
    match (row.enabled, row.loaded) {
        (true, false) => match &row.reason {
            Some(reason) => (STUCK, reason.clone()),
            None => ("Mods", "after a restart".to_owned()),
        },
        (false, true) => ("Mods", "after a restart".to_owned()),
        _ => ("Mods", String::new()),
    }
}

/// What stands beside a mod in the list: its switch, and what there is to know about it.
fn detail(view: &View, row: &Row, group: &str, words: &str) -> String {
    if group == STUCK {
        return words.to_owned();
    }
    if !words.is_empty() {
        let on = match row.enabled {
            true => "On",
            false => "Off",
        };
        return format!("{on} {words}");
    }
    if view.settings.iter().any(|setting| setting.owner == row.id) {
        return "Settings".to_owned();
    }
    String::new()
}

/// Every mod with its switch, those that are on but not running first. A mod keeps its place when it is switched. Gives the one
/// that was picked.
pub(super) fn list(ui: &mut egui::Ui, state: &mut State, view: &View, asks: &mut Vec<Ask>) -> Option<String> {
    if !kit::searching(ui.ctx()) && !view.rows.is_empty() {
        kit::before_selection(ui, state.chosen.is_some(), |ui| state.filters.show(ui, &view.rows));
    }
    if matches!(state.filters.status, Filter::All | Filter::Problems) && state.filters.category.is_none() {
        for problem in &view.broken {
            kit::warn(ui, problem);
        }
    }
    let mut rows: Vec<(usize, &Row, &'static str, String)> = view
        .rows
        .iter()
        .enumerate()
        .filter(|(_, r)| {
            state.filters.category.is_none_or(|cat| cat == r.category()) && state.filters.status.accepts(r)
        })
        .map(|(at, row)| {
            let (group, words) = standing(row);
            (
                at,
                row,
                match group {
                    STUCK => STUCK,
                    _ => row.category().label(),
                },
                words,
            )
        })
        .collect();
    rows.sort_by_key(|(_, row, group, _)| (*group != STUCK, row.category(), row.title.to_lowercase()));
    let entries: Vec<Entry> = rows
        .iter()
        .map(|(_, row, group, words)| Entry {
            name: row.title.clone(),
            detail: detail(view, row, group, words),
            chosen: state.chosen.as_deref() == Some(row.id.as_str()),
            toggle: Some(row.enabled),
            tag: group,
            words: row.keywords(),
            ..Entry::default()
        })
        .collect();
    let help = "Opens the mod: its settings and what it changes. Left and right switch it on and off.";
    match kit::filtered_list(ui, "mods", &entries, help)? {
        Asked::Vary { at, .. } => {
            asks.push(Ask::Switch(rows[at].0));
            None
        }
        Asked::Take(at) | Asked::Remove(at) => Some(rows[at].1.id.clone()),
    }
}

#[derive(Default)]
pub(super) struct Preview {
    id: String,
    texture: Option<egui::TextureHandle>,
    loading: Option<std::thread::JoinHandle<Option<egui::ColorImage>>>,
}

impl Preview {
    fn show(&mut self, ui: &mut egui::Ui, row: &Row) {
        if self.id != row.id {
            self.id = row.id.clone();
            self.texture = None;
            self.loading = None;
            let Some(path) = row.details.picture() else {
                return;
            };
            self.loading = Some(std::thread::spawn(move || {
                catalog::preview(&path).map(|p| {
                    egui::ColorImage::from_rgba_unmultiplied([p.width() as usize, p.height() as usize], p.as_raw())
                })
            }));
        }
        if self.loading.as_ref().is_some_and(|job| job.is_finished())
            && let Some(job) = self.loading.take()
        {
            self.texture = job
                .join()
                .ok()
                .flatten()
                .map(|p| ui.ctx().load_texture("mod preview", p, egui::TextureOptions::LINEAR));
        }
        if let Some(texture) = &self.texture {
            let size = texture.size_vec2();
            let scale = (ui.available_width() / size.x).min(160. / size.y).min(1.);
            ui.image((texture.id(), size * scale));
        }
    }
}

pub(super) fn summary(ui: &mut egui::Ui, row: &Row, preview: &mut Preview) {
    if !row.about.is_empty() {
        kit::note(ui, &row.about);
    }
    if !row.details.authors.is_empty() {
        kit::note(ui, &format!("By {}", row.details.authors));
    }
    let timing = match row.live {
        true => "Changes right away",
        false => "Needs restart",
    };
    let version = match row.version.is_empty() {
        true => String::new(),
        false => format!("v{}   /   ", row.version),
    };
    kit::note(
        ui,
        &format!("{}   /   {version}{}   /   {timing}", row.category().label(), row.details.inventory().size()),
    );
    preview.show(ui, row);
}

pub(super) fn credits(ui: &mut egui::Ui, row: &Row) {
    let details = &row.details;
    for (name, value) in
        [("License", &details.license), ("Credits", &details.credits), ("What changed", &details.changelog)]
    {
        if !value.is_empty() {
            kit::note(ui, &format!("{name} - {value}"));
        }
    }
    if let Some(url) = &details.homepage
        && kit::link(ui, "Project homepage", "Open", url)
    {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

pub(super) fn contents(ui: &mut egui::Ui, row: &Row) {
    let inventory = row.details.inventory();
    if inventory.groups.keys().all(|kind| *kind == "Replacement sets") {
        return;
    }
    kit::heading(ui, "In this mod");
    for (kind, names) in &inventory.groups {
        if *kind == "Replacement sets" {
            continue;
        }
        let label = kind.to_ascii_lowercase();
        let noun = match names.len() {
            1 => label.strip_suffix('s').unwrap_or(&label),
            _ => &label,
        };
        kit::group(ui, &format!("{} {noun}", names.len()), |ui| {
            for name in names.iter().take(super::LISTED) {
                kit::note(ui, name);
            }
            if names.len() > super::LISTED {
                kit::note(ui, &format!("And {} more.", names.len() - super::LISTED));
            }
        });
    }
}
