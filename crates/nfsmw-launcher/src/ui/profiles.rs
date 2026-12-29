//! Small named sets of switches and priorities. All values go in one file beside config.toml.
//! Applying a set changes the switch list and the priorities in one write.

use crate::i18n::t;
use anyhow::{Context, Result, ensure};
use eframe::egui::Ui;
use nfsmw_config::modding::priority;
use nfsmw_config::settings::mods::{ALLOWLIST_KEY, DISABLED_KEY, ModsMode, merge_list, parse_list};
use std::path::Path;
use toml::{Table, Value};

use super::widgets::{self, Mark, Tone};
use crate::{app::App, config, library::Library};

const RECOVERY: &str = "Before turning off all";

fn save(path: &Path, name: &str, library: &Library) -> Result<()> {
    ensure!(!name.trim().is_empty() && name.len() <= 80, t!("profiles-name-length"));
    let mut profile = Table::new();
    for item in &library.items {
        let row = &item.row;
        let mut entry = Table::new();
        entry.insert("enabled".into(), Value::Boolean(row.enabled));
        if row.ordered {
            entry.insert("priority".into(), Value::Integer(row.priority.into()));
        }
        profile.insert(row.id.clone(), Value::Table(entry));
    }
    config::set(path, name, Some(Value::Table(profile)))
}

fn apply(path: &Path, library: &Library, profile: Option<&Table>) -> Result<()> {
    let key = match library.mode {
        ModsMode::Off => anyhow::bail!(t!("profiles-mods-off")),
        ModsMode::All => DISABLED_KEY,
        ModsMode::Allowlist => ALLOWLIST_KEY,
    };
    let config = config::read(path)?;
    let text = toml::to_string(&config)?;
    let mut list = parse_list(&text, key);
    let mut priorities = priority::read(&config);
    for item in &library.items {
        let id = &item.row.id;
        let mut on = false;
        if let Some(set) = profile {
            let Some(entry) = set.get(id) else {
                continue;
            };
            on = entry.get("enabled").and_then(Value::as_bool).with_context(|| t!("profiles-invalid-switch"))?;
            priorities.remove(id);
            if let Some(value) = entry.get("priority") {
                priorities.insert(
                    id.clone(),
                    i32::try_from(value.as_integer().with_context(|| t!("profiles-invalid-priority"))?)?,
                );
            }
        }
        list.retain(|other| other != id);
        if on == (key == ALLOWLIST_KEY) {
            list.push(id.clone());
        }
    }
    let mut next: Table = merge_list(&text, key, &list)?.parse()?;
    if profile.is_some() {
        next.insert(priority::TABLE.into(), Value::try_from(priorities)?);
    }
    config::edit(path, |table| *table = next)
}

impl App {
    pub(super) fn profile_controls(&mut self, ui: &mut Ui, library: &Library) {
        let path = self.paths.config.with_file_name("mod-profiles.toml");
        let Some(sets) = &self.mods.sets else {
            widgets::marked(ui, Mark::Bad, t!("profiles-read-error"));
            return;
        };
        let mut result = None;
        ui.horizontal_wrapped(|ui| {
            ui.add(
                eframe::egui::TextEdit::singleline(&mut self.mods.name)
                    .hint_text(t!("profiles-name"))
                    .desired_width(140.),
            );
            let name = self.mods.name.trim();
            let label = match sets.contains_key(name) {
                true => t!("profiles-replace"),
                false => t!("profiles-save"),
            };
            if widgets::button_sized(ui, Tone::Plain, label, 14.).clicked() {
                result = Some(save(&path, name, library).map(|()| t!("profiles-saved")));
            }
            if !sets.is_empty() {
                eframe::egui::ComboBox::from_id_salt("profiles").selected_text(t!("profiles-load")).show_ui(ui, |ui| {
                    for (name, set) in sets {
                        if ui
                            .selectable_label(
                                false,
                                if name == RECOVERY { t!("profiles-recovery-name") } else { name.clone() },
                            )
                            .clicked()
                        {
                            result = Some(
                                set.as_table()
                                    .with_context(|| t!("profiles-invalid"))
                                    .and_then(|set| apply(&self.paths.config, library, Some(set)))
                                    .map(|()| t!("profiles-loaded")),
                            );
                            self.mods.name = name.clone();
                        }
                    }
                });
            }
            if library.items.iter().any(|i| i.row.enabled)
                && widgets::button_sized(ui, Tone::Danger, t!("profiles-off"), 14.).clicked()
            {
                result = Some(
                    save(&path, RECOVERY, library)
                        .and_then(|()| apply(&self.paths.config, library, None))
                        .map(|()| t!("profiles-recovery-help")),
                );
            }
        });
        if let Some(result) = result {
            self.message = Some(match result {
                Ok(line) => (Mark::Good, line.to_owned()),
                Err(error) => (Mark::Bad, crate::actions::operation_error(error)),
            });
            self.mods.sets = config::read(&path).ok();
            self.read_library(ui.ctx());
        }
    }
}

#[test]
fn profiles_preserve_new_mods_and_unrelated_settings_in_both_modes() {
    use crate::library::tests::{Place, write_mod};
    for mode in ["all", "allowlist"] {
        let place = Place::new(&format!("profiles-{mode}"));
        let path = place.config();
        let sets = place.0.join("sets.toml");
        std::fs::write(
            &path,
            format!("[mods]\nmode='{mode}'\nallowlist=['a','b']\n[mods.a]\ncustom=42\n[mods_priority]\na=7"),
        )
        .unwrap();
        write_mod(&place.mods().join("a"), "a", "");
        save(&sets, "A / B", &place.read()).unwrap();
        apply(&path, &place.read(), None).unwrap();
        assert!(!place.read().items[0].row.enabled);
        write_mod(&place.mods().join("b"), "b", "");
        priority::save(&path, &Default::default()).unwrap();
        let stored = config::read(&sets).unwrap();
        apply(&path, &place.read(), stored["A / B"].as_table()).unwrap();
        let library = place.read();
        assert!(library.items.iter().all(|i| i.row.enabled));
        assert_eq!(library.items[0].row.priority, 7);
        assert_eq!(config::read(&path).unwrap()["mods"]["a"]["custom"].as_integer(), Some(42));
    }
}
