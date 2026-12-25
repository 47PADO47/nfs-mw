//! The settings the mods declare in their manifests (`[[setting]]`, docs/specs/mod-requirements.md): rows of the Mods page like the ones
//! mods register from code, kept and saved the same way, and asked by the conditions of the mods' content (`when = "..."`).

use blackbox_modding::host::{Condition, MenuRowSpec};

use super::bridge::Bridge;
use crate::modding::content::{ModDir, roads};

impl Bridge {
    /// Add the settings `mods` declare to the rows of the Mods page, each with the value an earlier run saved.
    pub fn declare_settings(&self, mods: &[ModDir]) {
        for m in mods {
            for setting in &m.settings {
                let row = MenuRowSpec {
                    kind: setting.kind.clone(),
                    name: &setting.id,
                    label: &setting.label,
                    default: setting.default,
                };
                if let Err(error) = super::menus::add(self, &m.id, &row, &setting.help, Box::new(|_| {})) {
                    log::warn!("mod {}: the setting {:?} is not added: {error:?}", m.id, setting.id);
                }
            }
        }
    }

    /// Whether `when` holds for the settings of the mod `owner` as they are now. One it does not have does not hold.
    pub(super) fn holds(&self, owner: &str, when: &Condition) -> bool {
        let rows = self.menu_rows.borrow();
        let row = rows.iter().find(|row| row.owner == owner && row.name == when.setting);
        row.is_some_and(|row| when.holds(&row.kind, row.value))
    }

    /// Switch the replacements of the mod `owner` off (`parked`) or on again. The next frame shows it.
    pub fn park(&self, owner: &str, parked: bool) {
        let mut all = self.parked.borrow_mut();
        match parked {
            true => all.insert(owner.to_owned()),
            false => all.remove(owner),
        };
    }

    /// Give the renderer's side the looks of the roads as the settings of the mods that make them are now.
    pub(super) fn publish_road_looks(&self) {
        let rows = self.menu_rows.borrow();
        roads::publish(
            |owner, setting| {
                let row = rows.iter().find(|row| row.owner == owner && row.name == setting)?;
                Some(row.value)
            },
            |owner| self.is_parked(owner),
        );
    }

    /// Whether the replacements of the mod `owner` are switched off.
    pub fn is_parked(&self, owner: &str) -> bool {
        self.parked.borrow().contains(owner)
    }
}
