//! The rows of this panel that the home page shows too.
use super::{camera, kit, police, testing, traffic};
use crate::extra_options::{Action, State};
use crate::settings::Settings;

/// The view to drive with. Why it could not be kept, if so.
pub(in crate::devtools) fn view(ui: &mut egui::Ui, settings: &mut Settings) -> Option<String> {
    kit::heading(ui, "Driving");
    camera::view(ui, settings)
}

pub(in crate::devtools) fn driving(ui: &mut egui::Ui, state: &mut State, actions: &mut Vec<Action>) {
    police::on_or_off(ui, state);
    traffic::on_or_off(ui, state);
    testing::endless(ui, state);
    testing::car(ui, actions);
    camera::free_row(ui, state, actions);
    testing::pause(ui, state);
}
