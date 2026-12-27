//! The widgets every developer panel is made of (`docs/devtools.md`): one docked shell with the panels as tabs, and rows that are
//! a label on the left and a control on the right.
//!
//! A row is one stop for the keyboard and the controller: up and down walk the rows, left and right change the value, Enter (A)
//! presses, Backspace (X) puts the default back. What a row does is said in the footer while the row is under the pointer or has
//! the focus, so the page itself stays short. While something is searched, a row draws only when its words match; the page Changed, which the
//! shell adds after a panel's own, draws the rows that are not at their default (`changed`).

mod buttons;
mod changed;
mod colour;
mod controls;
#[cfg(test)]
pub(crate) mod driver;
mod list;
mod look;
mod names;
mod pick;
mod row;
mod section;
mod shell;
#[cfg(test)]
mod tests;

pub(crate) use buttons::{action, buttons, link};
use changed::only_changed;
pub(crate) use colour::{colour, colour_or};
pub(crate) use controls::{Fmt, slider, text, toggle};
pub(crate) use list::{Asked, Entry, filtered_list, list};
pub(crate) use look::Look;
pub(crate) use pick::{pick, pick_named};
pub(crate) use row::stat;
pub(crate) use section::{group, heading, needs, note, warn};
pub(in crate::devtools) use shell::begin_pass;
pub(crate) use shell::{Dock, Shell, inset, leave_search, pad, request, search_for, searched, take_request};

use egui::{Context, Id};

/// The keys the controller's extra buttons arrive as (`pad_nav`): no keyboard has them, so nothing else reads them.
pub(crate) mod keys {
    use egui::Key;
    pub(crate) const PREVIOUS_SECTION: Key = Key::F21;
    pub(crate) const NEXT_SECTION: Key = Key::F22;
    pub(crate) const PREVIOUS_PANEL: Key = Key::F23;
    pub(crate) const NEXT_PANEL: Key = Key::F24;
    pub(crate) const RESET: Key = Key::F25;
}

/// What the kit remembers between rows and between frames.
#[derive(Clone, Default)]
pub(super) struct State {
    /// The page the rows belong to, so equal labels on two pages are two widgets.
    scope: Option<Id>,
    /// The page drawn last.
    page: Option<Id>,
    /// The rows and groups drawn this pass: two with the same label on one page are still two widgets.
    used: std::collections::HashSet<Id>,
    /// What is searched, in lower case; empty for no search.
    query: String,
    /// The heading waiting for a matching row, while something is searched.
    heading: Option<String>,
    /// The page of what is not at its default, while it is open.
    changed: Option<changed::Page>,
    /// The rows that follow belong to one that is shown already, so they are shown too.
    within: bool,
    /// The rows drawn since the page began.
    rows: usize,
    /// The help of the row under the pointer, and of the row with the focus: this pass's.
    hovered: Option<Help>,
    focused: Option<Help>,
    /// The last pass's, which the footer shows.
    shown: Option<Help>,
    /// Why the rows that follow cannot be used.
    needs: Option<String>,
    /// The next row takes the focus: a panel or a page was just opened with a controller.
    focus_first: bool,
    /// A controller drives the panels: its buttons are named in place of the keys.
    pub pad: bool,
    /// The controller holds the panels out of the way, to see the game behind them.
    pub peek: bool,
    /// How far the right stick asks the page to scroll.
    pub scroll: f32,
    /// The right edge of the docked panel this pass and the last, for the overlays beside it.
    dock: (f32, f32),
    request: Option<super::panels::Request>,
    /// The panel drawn this pass, and the last one's.
    panel: (Option<super::panels::Panel>, Option<super::panels::Panel>),
    /// The text of the search field as it was typed.
    typed: String,
    /// The width the docked panel was dragged to.
    pub width: Option<f32>,
}

/// The footer's text for one row.
#[derive(Clone, Default, PartialEq)]
struct Help {
    title: String,
    text: String,
    /// The row has a default to go back to and is not on it.
    changed: bool,
}

impl State {
    /// The id of the widget called `name` on this page.
    fn id_of(&mut self, kind: &str, name: &str) -> Id {
        let mut id = self.scope.unwrap_or(Id::NULL).with((kind, name));
        while !self.used.insert(id) {
            id = id.with("again");
        }
        id
    }
}

/// Read or change the kit's state. `f` must not use the context: its lock is held.
pub(super) fn with<R>(ctx: &Context, f: impl FnOnce(&mut State) -> R) -> R {
    ctx.data_mut(|data| f(data.get_temp_mut_or_default(Id::new("devtools_kit"))))
}

/// Whether rows are picked from every page, by a search or for being changed: a panel then draws all its sections, open.
pub(crate) fn searching(ctx: &Context) -> bool {
    with(ctx, |state| !state.query.is_empty() || state.changed.is_some())
}

/// Keep controller focus on the selected item when returning past a list's filters.
pub(super) fn before_selection(ui: &mut egui::Ui, selected: bool, filters: impl FnOnce(&mut egui::Ui)) {
    let returning = selected && with(ui.ctx(), |state| std::mem::take(&mut state.focus_first));
    filters(ui);
    if returning {
        with(ui.ctx(), |state| state.focus_first = true);
    }
}
