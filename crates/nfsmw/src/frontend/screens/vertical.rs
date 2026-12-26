//! The stack's vertical menus: the list a screen publishes with its footer hints, the row under the pointer, and the pad
//! a vertical menu sees (`ui/theme/remastered/menu`, `ui/theme/custom/menu`). The places come from the look that draws
//! the list (`geometry.rs`).

use glam::Vec2;

use super::geometry::ListGeometry;
use super::{Env, Pick, Screen, Screens, legend};
use crate::frontend::logic::{Footer, Way};
use crate::frontend::prompts::HintLabel;
use crate::input::Action;
use crate::ui::prompts::Prompt;
use crate::ui::theme::{MenuHint, MenuList, MenuStyle, Tabs};

impl Screens {
    /// The screen's list with the footer hints and the window's aspect filled in.
    pub(super) fn list_of(
        &self,
        screen: &Screen,
        bindings: &crate::input::Bindings,
        device: crate::input::InputDevice,
    ) -> Option<MenuList> {
        let mut list = screen.logic.list(&self.assets)?;
        let custom = matches!(self.geometry, ListGeometry::Custom { .. });
        let word = match custom {
            true => legend::accept_word(&list),
            false => HintLabel::Accept,
        };
        let said = |label| match label {
            HintLabel::Accept => word,
            other => other,
        };
        list.hints = crate::frontend::prompts::hint_set(&screen.name, screen.logic.footer(), bindings, device)
            .into_iter()
            .map(|(keys, label, action)| MenuHint { keys, label: said(label).text(), action, ..MenuHint::default() })
            .collect();
        list.aspect = self.aspect;
        if offers_accept(&list, screen.logic.footer()) {
            let keys = vec![crate::ui::prompts::for_action(bindings, Action::MenuAccept, device)];
            let label = word.text();
            list.hints.insert(0, MenuHint { keys, label, action: Some(Action::MenuAccept), ..MenuHint::default() });
        }
        if custom {
            legend::in_order(&mut list.hints);
        }
        let key = |action| (crate::ui::prompts::for_action(bindings, action, device), action);
        self.add_tabs(screen, &mut list, [key(Action::MenuTriggerLeft), key(Action::MenuTriggerRight)]);
        Some(list)
    }

    /// Puts the page's tabs among its hints when the look in use has places for them.
    fn add_tabs(&self, screen: &Screen, list: &mut MenuList, keys: [(Prompt, Action); 2]) {
        if !matches!(self.geometry, ListGeometry::Custom { .. }) {
            return;
        }
        let Some(tabs) = screen.logic.tabs().or_else(|| Tabs::of(list)) else { return };
        // The keys at the ends of the tabs say what a hint at the foot would say again.
        list.hints.retain(|hint| hint.keys != [keys[0].0.clone(), keys[1].0.clone()]);
        list.hints.extend(tabs.hints(keys));
    }

    /// The entry of the top screen's vertical list under a point, when the top screen is one.
    pub(super) fn row_at(&self, point: Vec2) -> Option<usize> {
        let top = self.stack.last().filter(|top| top.logic.vertical())?;
        let mut list = top.logic.list(&self.assets)?;
        // A tab lies where it does whatever key is beside it.
        let key = |action| (Prompt::Key(String::new()), action);
        self.add_tabs(top, &mut list, [key(Action::MenuTriggerLeft), key(Action::MenuTriggerRight)]);
        self.geometry.row_at(point, &list, self.aspect)
    }

    /// Which way a click at `point` presses a row of the top screen's list: back on the left chevron, forward on the right.
    pub(super) fn way_at(&self, point: Vec2) -> Way {
        self.geometry.way_at(point, self.aspect)
    }

    /// How far along the value column of a row a point is, from 0 at its left edge to 1 at its right.
    pub(super) fn along_at(&self, point: Vec2) -> f32 {
        self.geometry.along_at(point, self.aspect)
    }

    /// Whether the top screen is a vertical list: the package's own icons are not on screen then, so they take no clicks.
    pub(in crate::frontend) fn top_is_vertical(&self) -> bool {
        self.stack.last().is_some_and(|top| top.logic.vertical())
    }

    /// The pointer moved to `point` (`None` when it left the window): a vertical menu selects the row under it. A pointer
    /// that has not moved changes nothing, so the keys and the pad keep the selection.
    pub fn hover_row(&mut self, point: Option<Vec2>, env: &mut Env) {
        if std::mem::replace(&mut self.pointer, point) == point {
            return;
        }
        let Some(row) = point.and_then(|p| self.row_at(p)) else { return };
        self.on_top(env, |logic, cx| {
            logic.pick_row(cx, row, Pick::Hover);
            true
        });
    }
}

/// Whether the footer of `list` has to add Accept to what `footer` gives: a menu of places to go says how to go there,
/// also where the original's footer leaves it out (its main menu shows only Quit).
fn offers_accept(list: &MenuList, footer: Footer) -> bool {
    let menu = matches!(list.style, MenuStyle::Main | MenuStyle::Sub | MenuStyle::Pause);
    let known = list.hints.iter().any(|hint| hint.action == Some(Action::MenuAccept));
    menu && !known
        && !list.has_values()
        && !list.entries.is_empty()
        && matches!(footer, Footer::Standard | Footer::BackOnly)
}

/// The pad a vertical menu sees: Up and Down do what Left and Right do on the icon row, and Left and Right
/// nothing, or what the triggers do on a page with `filters`. The runtime then repeats a held direction and plays the
/// menu's sounds as it always did.
pub(super) fn vertical_pad(mask: u32, filters: bool) -> u32 {
    use blackbox_feng::runtime::pad;
    let mut out = mask & !(pad::UP | pad::DOWN | pad::LEFT | pad::RIGHT);
    if mask & pad::UP != 0 {
        out |= pad::LEFT;
    }
    if mask & pad::DOWN != 0 {
        out |= pad::RIGHT;
    }
    if filters && mask & pad::LEFT != 0 {
        out |= pad::LTRIGGER;
    }
    if filters && mask & pad::RIGHT != 0 {
        out |= pad::RTRIGGER;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::vertical_pad;
    use blackbox_feng::runtime::pad;

    #[test]
    fn up_and_down_become_left_and_right_and_the_sideways_keys_do_nothing() {
        assert_eq!(vertical_pad(pad::UP, false), pad::LEFT);
        assert_eq!(vertical_pad(pad::DOWN, false), pad::RIGHT);
        assert_eq!(vertical_pad(pad::LEFT | pad::RIGHT, false), 0, "a vertical list has no sideways");
        assert_eq!(vertical_pad(pad::ACCEPT | pad::DOWN, false), pad::ACCEPT | pad::RIGHT, "the other buttons pass");
        assert_eq!(vertical_pad(pad::LEFT, true), pad::LTRIGGER, "a page with filters steps through them");
        assert_eq!(vertical_pad(pad::RIGHT | pad::UP, true), pad::RTRIGGER | pad::LEFT);
    }
}
