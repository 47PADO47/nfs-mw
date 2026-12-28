//! Named presets of the garage and the testing options: a list to load from, and a name to save under.
use std::path::PathBuf;

use crate::devtools::kit::{self, Asked, Entry};

#[derive(Clone, Default)]
pub struct Picker {
    pub(crate) path: Option<PathBuf>,
    pub(crate) name: String,
    names: Vec<String>,
    selected: String,
    initialized: bool,
    message: Option<Result<String, String>>,
}

pub enum Action {
    Save,
    Load,
}

impl Picker {
    /// The presets kept in `filename`, beside the config: one press loads one.
    pub fn show(&mut self, ui: &mut egui::Ui, filename: &str) -> Option<Action> {
        if !self.initialized {
            self.initialized = true;
            if self.path.is_none() {
                self.path = crate::settings::Settings::config_path().map(|p| p.with_file_name(filename));
            }
            self.refresh();
        }
        let entry = |name: &String| Entry {
            name: name.clone(),
            chosen: *name == self.selected,
            removable: true,
            ..Default::default()
        };
        let entries: Vec<Entry> = self.names.iter().map(entry).collect();
        let mut action = None;
        if entries.is_empty() {
            kit::note(ui, "None saved yet.");
        } else {
            match kit::list(ui, filename, &entries, "Loads it.") {
                Some(Asked::Take(at)) => {
                    self.selected = entries[at].name.clone();
                    self.name = self.selected.clone();
                    action = Some(Action::Load);
                }
                Some(Asked::Remove(at)) => self.delete(&entries[at].name),
                Some(Asked::Vary { .. }) | None => {}
            }
        }
        kit::text(ui, "Name", &mut self.name, "New or existing name", "An existing name is replaced.");
        kit::needs(ui, !self.name.trim().is_empty(), "Give it a name first.", |ui| {
            let renames = !self.selected.is_empty() && self.selected != self.name.trim();
            let verbs: &[&str] = match renames {
                true => &["Save", "Rename"],
                false => &["Save"],
            };
            let help = "Save keeps what is set now under this name. Rename gives the loaded one this name.";
            match kit::buttons(ui, "Under this name", verbs, help) {
                Some(0) => action = Some(Action::Save),
                Some(_) => self.rename(),
                None => {}
            }
        });
        match &self.message {
            Some(Ok(text)) => kit::note(ui, text),
            Some(Err(text)) => kit::warn(ui, text),
            None => {}
        }
        action
    }

    fn file(&self) -> anyhow::Result<&std::path::Path> {
        self.path.as_deref().ok_or_else(|| anyhow::anyhow!("No user config folder"))
    }

    fn rename(&mut self) {
        let result = self.file().and_then(|path| super::rename(path, &self.selected, &self.name));
        if result.is_ok() {
            self.selected = self.name.trim().into();
        }
        self.report(result.map(|()| "Renamed.".into()));
        self.refresh();
    }

    fn delete(&mut self, name: &str) {
        let result = self.file().and_then(|path| super::delete(path, name));
        if result.is_ok() && self.selected == name {
            self.selected.clear();
        }
        self.report(result.map(|()| format!("{name} is deleted.")));
        self.refresh();
    }

    fn refresh(&mut self) {
        let result = self.file().and_then(super::names);
        match result {
            Ok(names) => self.names = names,
            Err(error) => self.report(Err(error)),
        }
    }

    pub fn save(&mut self, payload: anyhow::Result<String>) {
        let result = payload.and_then(|payload| {
            let path = self.file()?;
            super::save(path, &self.name, &payload)?;
            Ok(format!("{} is saved.", self.name.trim()))
        });
        if result.is_ok() {
            self.name = self.name.trim().to_owned();
            self.selected = self.name.clone();
        }
        self.refresh();
        self.report(result);
    }

    pub fn load(&self) -> anyhow::Result<String> {
        super::load(self.file()?, &self.name)
    }

    pub fn report(&mut self, result: anyhow::Result<String>) {
        self.message = Some(result.map_err(|e| format!("{e:#}")));
    }
}
