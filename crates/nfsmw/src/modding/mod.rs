//! Native mods (ADR 0005): the game's side of the mod host.
//!
//! The loader and the dispatcher live in `blackbox-modding` (feature `host`). This module decides which mods may load
//! ([`policy`], from the `mods` setting and `--no-mods`), starts them and adds their `files/` folders to the install
//! ([`open_install`]), sends the frame events ([`ModsPlugin`]), and answers the `mods` console command ([`listing`]).
//! The game offers its interfaces, in [`backends`]: console commands and lines (`bb.commands`), hotkeys (`bb.input`),
//! the day clock (`bb.time`), minimap blips (`bb.map`) and the options rows (`bb.menus`), and the `nfsmw.*` ones: the
//! pursuit (`nfsmw.pursuit`), and career and races, which are offered with no state yet. The chase reaches the mods
//! through [`outbox`] and [`pursuit_feed`]: the world publishes it, the events go out at `ModsPost`. The mods get the log
//! and the events as well.

mod backends;
#[cfg(test)]
thread_local! {pub(crate) static TEST_FINISH_LAB: std::cell::Cell<bool> = const {std::cell::Cell::new(false)};}
pub(crate) fn finish_lab() -> bool {
    #[cfg(test)]
    if TEST_FINISH_LAB.get() {
        return true;
    }
    content::career_mods::active().finish_lab
}
pub mod camera_views;
mod console;
pub(crate) mod content;
pub(crate) mod cop_rows;
mod events;
mod mw_events;
mod open;
pub mod outbox;
mod plugin;
pub mod pursuit_feed;
pub mod races_feed;
pub mod road_feed;
mod runtime;
pub(crate) mod textures;

#[cfg(test)]
mod hello_tests;
#[cfg(test)]
mod tests;

pub(crate) use nfsmw_config::modding::{changes, layers, live, manager, other_games, policy, priority};

pub use backends::menus::{RowInfo, change as change_menu_row, choose as choose_menu_row, rows as menu_rows};
pub use backends::settings::{
    change as change_gameplay_option, info as gameplay_option, visible as visible_gameplay_options,
    visible_index as visible_option_index,
};
pub use backends::ui::{
    any_theme as has_ui_themes, chosen_display as ui_theme_display, step_choice as step_ui_theme_choice,
};
pub use console::{answer, has_command, help_entries, run_command};
pub use open::open_install;
pub use plugin::ModsPlugin;
pub use runtime::Mods;

#[cfg(test)]
pub(crate) fn road_trial_mods(root: std::path::PathBuf) -> Mods {
    use blackbox_modding::host::{Policy, RunMode};
    Mods::start(policy::offer(), backends::interfaces(), &Policy::All, &[root], RunMode::Normal)
}
