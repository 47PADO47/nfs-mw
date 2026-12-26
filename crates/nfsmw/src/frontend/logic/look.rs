//! Which look draws the menus, as the screens ask it: whether a theme lays the menus out as lists from the entries the
//! screens publish ([`Cx::list_look`]), and, for the list screens beyond the icon menus, whether the look in use draws
//! that screen ([`Cx::screen_list_look`]).
//!
//! Two looks draw lists: Remastered and Custom (`ui/theme/remastered/menu`, `ui/theme/custom/menu`). Both draw the main
//! menu, the option categories, the pause menu, the safe house, the option pages and the dialogs, which ask
//! [`Cx::list_look`]. The other list screens are named by a [`ListScreen`]: Custom draws the key list, the jukebox, the
//! credits, the Blacklist (PR 11b) and every other screen the stack has; the ones Remastered has no page for keep their FEng
//! packages under it.

use super::{Cx, Env};
use crate::settings::UiStyle;

/// A list screen beyond the icon menus, the option pages and the dialogs, as [`Cx::screen_list_look`] asks for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListScreen {
    /// The key list (`ControlsList`).
    Controls,
    /// The EA Trax playlist (`Jukebox`).
    Jukebox,
    /// The credits roll (`Credits`).
    Credits,
    /// The Blacklist's flow: the list of rivals and a rival's bio (both on the `Blacklist` slot), the safe house's way
    /// into it, and the reputation overview between them. The overview has no slot of its own, but it is where a list
    /// of rivals leads and where the boss race is started from, so it takes the list's input whenever the Blacklist is a
    /// list: otherwise the challenge could not be reached.
    Blacklist,
    /// The marker cards after a boss race (`SafehouseMarkers.fng`).
    Markers,
    /// A rival's rap sheet pages (`career_screens/rep_sheets`).
    RepSheets,
    /// The races of one rival (`rival_card.rs`): the way into the next one, and the pages between them and after them.
    /// Custom alone draws them.
    RivalRaces,
    /// The photo of a won race or of a speed trap (`photo.rs`). Custom alone draws it.
    Photo,
    /// The pages that tell something and wait: a region that opens, the end of the career. Custom alone draws them.
    Story,
    /// The title screen (`splash.rs`). Custom alone draws it.
    Title,
    /// The results of a race and of a pursuit (`RaceResults`). Custom alone draws them.
    Results,
    /// The car selects (`Car_Select.fng`: the career's, the car lot, the custom race's and the garage's Add Car). Custom
    /// alone draws them.
    Cars,
    /// Quick Play's brief (`quick_play/page.rs`). Custom alone draws it.
    Brief,
    /// The garage's pages of parts (`garage_ui/carousel`). Custom alone draws them.
    Garage,
    /// The loading screens (`loading_tips.rs`). Custom alone draws them.
    Loading,
    /// The inbox and its messages (`career_screens/sms.rs`). Custom alone draws them.
    Messages,
    /// The lists of races: the custom race's tracks and the challenge series. Custom alone draws them.
    Tracks,
    /// The player's rap sheet (`career_screens/rap_sheet/desk.rs`). Custom alone draws it.
    RapSheet,
    /// The race a marker on the road offers (`career_screens/rep_sheets/engage.rs`). Custom alone draws it.
    RoadEvent,
    /// The notice of a lost controller (`controller_unplugged.rs`). Custom alone draws it.
    Unplugged,
}

impl ListScreen {
    /// Every list screen, for the tests' truth table.
    #[cfg(test)]
    pub const ALL: [ListScreen; 20] = [
        ListScreen::Controls,
        ListScreen::Jukebox,
        ListScreen::Credits,
        ListScreen::Blacklist,
        ListScreen::Markers,
        ListScreen::RepSheets,
        ListScreen::RivalRaces,
        ListScreen::Photo,
        ListScreen::Story,
        ListScreen::Title,
        ListScreen::Results,
        ListScreen::Cars,
        ListScreen::Brief,
        ListScreen::Garage,
        ListScreen::Loading,
        ListScreen::Messages,
        ListScreen::Tracks,
        ListScreen::RapSheet,
        ListScreen::RoadEvent,
        ListScreen::Unplugged,
    ];

    /// Whether the Remastered look draws this screen as a list. Custom draws every one.
    fn remastered_draws(self) -> bool {
        match self {
            ListScreen::Controls
            | ListScreen::Jukebox
            | ListScreen::Credits
            | ListScreen::Blacklist
            | ListScreen::Markers
            | ListScreen::RepSheets => true,
            ListScreen::RivalRaces
            | ListScreen::Photo
            | ListScreen::Story
            | ListScreen::Title
            | ListScreen::Results
            | ListScreen::Cars
            | ListScreen::Brief
            | ListScreen::Garage
            | ListScreen::Loading
            | ListScreen::Messages
            | ListScreen::Tracks
            | ListScreen::RapSheet
            | ListScreen::RoadEvent
            | ListScreen::Unplugged => false,
        }
    }
}

/// Whether `style` draws the menus as lists, when no mod theme took over (`mod_theme` false).
pub fn list_look_of(style: UiStyle, mod_theme: bool) -> bool {
    if mod_theme {
        return false;
    }
    matches!(style, UiStyle::Remastered | UiStyle::Custom)
}

/// Whether `style` draws `screen` as a list, when no mod theme took over (`mod_theme` false): Custom draws every list
/// screen, Remastered the ones it has a page for.
pub fn screen_list_look_of(screen: ListScreen, style: UiStyle, mod_theme: bool) -> bool {
    if !list_look_of(style, mod_theme) {
        return false;
    }
    match style {
        UiStyle::Remastered => screen.remastered_draws(),
        UiStyle::Custom => true,
        UiStyle::Original => false,
    }
}

impl Env<'_> {
    /// Whether the Custom look draws the menus, with no mod theme over it.
    pub fn custom_look(&self) -> bool {
        let mod_theme = self.mods.is_some_and(|mods| mods.ui_theme_choice().is_some());
        self.settings.ui_style == UiStyle::Custom && list_look_of(self.settings.ui_style, mod_theme)
    }
}

impl Cx<'_> {
    /// Whether a mod theme took the menus over (the Mods page's theme choice).
    fn mod_theme(&self) -> bool {
        self.mods.is_some_and(|mods| mods.ui_theme_choice().is_some())
    }

    /// Whether a list look (Remastered or Custom) draws the menus: the screen then publishes its entries as a list
    /// (`ScreenLogic::list`) and is driven as one, and the theme draws it.
    pub fn list_look(&self) -> bool {
        list_look_of(self.settings.ui_style, self.mod_theme())
    }

    /// Whether the look in use draws `screen` as a list. A screen the look does not draw keeps its FEng package.
    pub fn screen_list_look(&self, screen: ListScreen) -> bool {
        screen_list_look_of(screen, self.settings.ui_style, self.mod_theme())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_list_looks_are_remastered_and_custom_unless_a_mod_theme_took_over() {
        let cases = [
            (UiStyle::Original, false, false),
            (UiStyle::Remastered, false, true),
            (UiStyle::Custom, false, true),
            (UiStyle::Original, true, false),
            (UiStyle::Remastered, true, false),
            (UiStyle::Custom, true, false),
        ];
        for (style, mod_theme, list) in cases {
            assert_eq!(list_look_of(style, mod_theme), list, "{style:?}, mod theme {mod_theme}: list look");
        }
    }

    #[test]
    fn every_style_is_covered() {
        for style in UiStyle::ALL {
            let expected = style != UiStyle::Original;
            assert_eq!(list_look_of(style, false), expected, "{style:?}");
        }
    }

    #[test]
    fn each_list_screen_follows_the_looks_that_draw_it() {
        use ListScreen::*;
        // Screen, then whether Original, Remastered and Custom draw it as a list with no mod theme.
        let table = [
            (Controls, [false, true, true]),
            (Jukebox, [false, true, true]),
            (Credits, [false, true, true]),
            (Blacklist, [false, true, true]),
            (Markers, [false, true, true]),
            (RepSheets, [false, true, true]),
            (RivalRaces, [false, false, true]),
            (Photo, [false, false, true]),
            (Story, [false, false, true]),
            (Title, [false, false, true]),
            (Results, [false, false, true]),
            (Cars, [false, false, true]),
            (Brief, [false, false, true]),
            (Garage, [false, false, true]),
            (Loading, [false, false, true]),
            (Messages, [false, false, true]),
            (Tracks, [false, false, true]),
            (RapSheet, [false, false, true]),
            (RoadEvent, [false, false, true]),
            (Unplugged, [false, false, true]),
        ];
        assert_eq!(table.len(), ListScreen::ALL.len(), "every screen is in the table");
        for (screen, drawn) in table {
            for (style, expected) in [UiStyle::Original, UiStyle::Remastered, UiStyle::Custom].into_iter().zip(drawn) {
                assert_eq!(screen_list_look_of(screen, style, false), expected, "{screen:?} under {style:?}");
                assert!(!screen_list_look_of(screen, style, true), "{screen:?} under a mod theme over {style:?}");
            }
        }
    }
}
