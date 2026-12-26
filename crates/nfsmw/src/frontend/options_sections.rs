//! The sections of the option pages (docs/specs/menu-sections.md): rows grouped under a centred title, built on the abstract
//! menu model of `blackbox-ui` (`menu::SectionSet`). The first section of a page is the default one and has no title; every
//! row that is not named below is in it, so a page keeps the look it had. A section with no visible row shows no title.
//!
//! Which rows are in a named section is decided here, by their setting:
//!
//! - **Map**, **Driving** and **Accessibility** on the Custom HUD page.
//! - **Experimental**, on the Gameplay page: the rewrite's own additions that are off by default and have no counterpart in
//!   the original (Turn Signals, Cop Health Bars).
//! - **Picture**, **Effects**, **Display** and **Extras**, on the Advanced page of Video (`video_rows.rs`), after its quality
//!   choices.
//! - **Upscaling**, **Ray Tracing**, **Picture** and **More**, on the Video page, after the presets and the window.
//! - **RIDE 6**, on the Gameplay page: the rider rows (the gear switch and the gear a mod offers, the riding styles, the
//!   fingers on the levers), which only matter on RIDE 6 bikes.
//! - Then one section for each title the options mods declared (`bb.settings`, `mod_options::gameplay_rows`), after those,
//!   in the order the mods registered them. A mod that names no section has its rows in the default one.
//!
//! Sections that have the same title text are one section, so a mod can put a row under Experimental.

use blackbox_gfx::Capabilities;
use blackbox_ui::menu::SectionSet;

use super::category_rows::rows as own_rows;
use super::hud_options::HudSetting;
use super::{Row, Setting, Title, row};
use crate::frontend::logic::Category;
use crate::frontend::mod_options::SectionedRow;
use crate::settings::UiStyle;

impl Setting {
    /// Whether the row is a section title.
    pub fn is_heading(self) -> bool {
        matches!(self, Setting::Heading | Setting::ModHeading(_))
    }
}

impl Row {
    /// How the list treats the row (`blackbox_ui::menu`): a section title is not selected, pressed or stopped on.
    pub fn flags(&self) -> blackbox_ui::menu::EntryFlags {
        match self.setting.is_heading() {
            true => blackbox_ui::menu::EntryFlags::TITLE,
            false => blackbox_ui::menu::EntryFlags::ROW,
        }
    }
}

/// A named section of a page the game itself fills.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Group {
    Map,
    Driving,
    Accessibility,
    Experimental,
    Ride6,
    Upscaling,
    RayTracing,
    More,
    Picture,
    Effects,
    Display,
    Extras,
}

impl Group {
    /// The title the section shows.
    fn title(self) -> Title {
        Title::Key(match self {
            Group::Map => "options-section-map",
            Group::Driving => "options-section-driving",
            Group::Accessibility => "options-section-accessibility",
            Group::Experimental => "options-section-experimental",
            Group::Ride6 => "options-section-ride6",
            Group::Upscaling => "options-section-upscaling",
            Group::RayTracing => "options-section-ray-tracing",
            Group::More => "options-section-more",
            Group::Picture => "options-section-picture",
            Group::Effects => "options-section-effects",
            Group::Display => "options-section-display",
            Group::Extras => "options-section-extras",
        })
    }

    /// The sections of a page, in the order they are listed after the default one.
    fn of_page(category: Category, style: UiStyle) -> &'static [Group] {
        match category {
            Category::Hud if style == UiStyle::Custom => &[Group::Map, Group::Driving, Group::Accessibility],
            Category::Gameplay => &[Group::Experimental, Group::Ride6],
            Category::Video => &[Group::Upscaling, Group::RayTracing, Group::Picture, Group::More],
            Category::VideoAdvanced => &[Group::Picture, Group::Effects, Group::Display, Group::Extras],
            _ => &[],
        }
    }
}

/// The named section a row of the page is in, `None` for the default one.
pub(super) fn group_of(category: Category, setting: Setting) -> Option<Group> {
    use HudSetting::*;
    match (category, setting) {
        (Category::Hud, Setting::CustomHud(MapMode | MapOpacity | MapZoom | Guidance) | Setting::ContextMinimap(_)) => {
            Some(Group::Map)
        }
        (Category::Hud, Setting::CustomHud(Palette | HighContrast | MotionReduction)) => Some(Group::Accessibility),
        (
            Category::Hud,
            Setting::Player(_)
            | Setting::CustomHud(
                RaceInfo | PursuitInfo | FreeRoamExtras | WorldMarkers | AdvancedTelemetry | Notifications,
            ),
        ) => Some(Group::Driving),
        (
            Category::Gameplay,
            Setting::TrafficLights | Setting::TurnSignals | Setting::CopHealthBars | Setting::AirControl,
        ) => Some(Group::Experimental),
        (Category::Gameplay, Setting::RiderGear | Setting::Rider(_)) => Some(Group::Ride6),
        (Category::Video, setting) => super::video_rows::first_group_of(setting),
        (Category::VideoAdvanced, setting) => super::video_rows::group_of(setting),
        _ => None,
    }
}

/// The rows of a category in the order the page lists them (the rows in their sections), section titles left out and the
/// rows of mods not included: what the selection can stop on, one press of Down at a time.
#[cfg(test)]
pub fn rows(category: Category, caps: &Capabilities) -> Vec<Row> {
    let mut rows = page(category, caps, Vec::new());
    rows.retain(|row| !row.setting.is_heading());
    rows
}

/// The title of the Advanced page's section for the picture, where the colour grading of mods belongs.
pub fn picture_title() -> String {
    Group::Picture.title().text()
}

/// A section title row.
fn heading(title: Title) -> Row {
    row(Setting::Heading, title)
}

/// The rows of a page as the menu lists them: its own rows in their sections, then the rows `mods` declared (by section),
/// every section's title before its rows. Pages with no sections are their rows, as they were.
#[cfg(test)]
pub fn page(category: Category, caps: &Capabilities, mods: Vec<SectionedRow>) -> Vec<Row> {
    page_for(category, caps, mods, UiStyle::Original)
}

pub fn page_for(category: Category, caps: &Capabilities, mods: Vec<SectionedRow>, style: UiStyle) -> Vec<Row> {
    let own = own_rows(category, caps, style);
    let groups = Group::of_page(category, style);
    if groups.is_empty() && mods.is_empty() {
        return own;
    }
    let mut set = SectionSet::new();
    for group in groups {
        set.declare(&group.title().text(), heading(group.title()));
    }
    for row in own {
        match group_of(category, row.setting) {
            None => set.push_default(row),
            Some(group) => set.push(&group.title().text(), || heading(group.title()), row),
        }
    }
    for SectionedRow { row, section, heading } in mods {
        set.push(&section, || heading, row);
    }
    set.into_rows()
}

#[cfg(test)]
#[path = "options_sections_tests.rs"]
mod tests;
