//! The page of what is not at its default: the rows of all of a panel's pages that were changed, each with its way back.
use std::collections::HashSet;

use egui::Context;

use super::{row::Spec, with};

/// What the page is called in the list of pages.
pub(super) const NAME: &str = "Changed";

/// The page while it is open.
#[derive(Clone, Debug, Default)]
pub(super) struct Page {
    /// The heading over the rows that come now.
    under: String,
    /// The rows shown since the page was opened, by heading and label. They stay when they go back to their default, so nothing
    /// moves under the pointer and a slider can be dragged past it.
    shown: HashSet<(String, String)>,
}

impl Page {
    /// Whether a row belongs here. `heading`: the one that waits for its first row; empty when none does.
    pub(super) fn admit(&mut self, heading: &str, spec: &Spec<'_>) -> bool {
        if !heading.is_empty() {
            heading.clone_into(&mut self.under);
        }
        let key = (self.under.clone(), spec.label.to_owned());
        if !spec.changed {
            return self.shown.contains(&key);
        }
        self.shown.insert(key);
        true
    }
}

/// Whether the page of the changes is open.
pub(super) fn only_changed(ctx: &Context) -> bool {
    with(ctx, |state| state.changed.is_some())
}
