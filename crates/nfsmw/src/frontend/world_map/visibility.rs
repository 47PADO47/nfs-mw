//! Icon visibility is independent of the current tab and of GPS targets.

use super::{MapInput, PlacedBlip, WorldMap};

impl WorldMap {
    pub fn icon_label(&self, style: &str) -> String {
        let name = super::control::style_name(style);
        let label = match self.hidden.contains(&style) {
            true => crate::i18n::t!("map-type-hidden", name = name),
            false => name,
        };
        match self.editing_style().is_some_and(|(selected, _)| selected == style) {
            true => format!("> {label}"),
            false => label,
        }
    }

    pub fn editing_style(&self) -> Option<(&'static str, bool)> {
        let style = *self.filter.styles().get(self.editing?)?;
        Some((style, self.hidden.contains(&style)))
    }

    pub(super) fn visibility_input(&mut self, input: &MapInput, blips: &[PlacedBlip]) -> bool {
        let styles = self.filter.styles();
        let Some(mut row) = self.editing else {
            if !input.visibility {
                return false;
            }
            let focused = self.attached.take().and_then(|i| blips.get(i));
            self.editing = Some(focused.and_then(|b| styles.iter().position(|&s| s == b.style)).unwrap_or(0));
            self.legend_open = true;
            return true;
        };
        if input.back || input.visibility {
            self.editing = None;
            self.hold_focus = false;
            return true;
        }
        let count = styles.len();
        row = (row as isize + isize::from(input.jump)).rem_euclid(count as isize) as usize;
        self.editing = Some(row);
        if input.accept {
            let style = styles[row];
            match self.hidden.iter().position(|&s| s == style) {
                Some(index) => {
                    self.hidden.swap_remove(index);
                }
                None => self.hidden.push(style),
            }
        }
        true
    }
}
