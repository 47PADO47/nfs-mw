//! One line about an entry of the icon menus: what it opens, or why it is greyed out. The original's menus have no such
//! line; a list look shows it at the foot of the page (`ui/theme/custom/menu/list.rs`).

use super::custom_race::Mode;
use super::icon_items::{Icon, Id};
use super::logic::Category;
use crate::i18n::t;

/// The line about `icon`, empty when there is nothing worth saying.
pub fn about(icon: &Icon) -> String {
    match icon.enabled {
        true => opens(icon.id),
        false => locked(icon.id),
    }
}

/// Why an entry cannot be picked now.
fn locked(id: Id) -> String {
    match id {
        Id::Online => t!("menus-about-online-locked"),
        Id::JumpToSafeHouse => t!("menus-about-jump-locked"),
        Id::EndCoop => t!("menus-about-end-coop-locked"),
        Id::SafeHouseRapSheet => t!("menus-about-rap-sheet-locked"),
        _ => String::new(),
    }
}

/// What an entry opens.
fn opens(id: Id) -> String {
    match id {
        Id::Career => t!("menus-about-career"),
        Id::Challenge => t!("menus-about-challenge"),
        Id::QuickRace => t!("menus-about-quick-race"),
        Id::MyCars => t!("menus-about-my-cars"),
        Id::PerformanceTuning => t!("menus-about-tuning"),
        Id::LanPlay => t!("menus-about-lan"),
        Id::AliasManager => t!("menus-about-alias"),
        Id::Options => t!("menus-about-options"),
        Id::AliasCreate => t!("menus-about-alias-create"),
        Id::AliasLoad | Id::CareerLoad => t!("menus-about-alias-load"),
        Id::AliasSave => t!("menus-about-alias-save"),
        Id::AliasDelete => t!("menus-about-alias-delete"),
        Id::CareerResume => t!("menus-about-career-resume"),
        Id::CareerCoop => t!("menus-about-career-coop"),
        Id::CareerNew => t!("menus-about-career-new"),
        Id::QuickPlay => t!("menus-about-quick-play"),
        Id::CustomRace => t!("menus-about-custom-race"),
        Id::SplitScreen => t!("menus-about-split-screen"),
        Id::CustomMode(mode) => race(mode),
        Id::Controls => t!("menus-about-controls"),
        Id::ControlOptions => t!("menus-about-control-options"),
        Id::EaTrax => t!("menus-about-trax"),
        Id::Credits => t!("menus-about-credits"),
        Id::Category(category) => page(category),
        Id::RestartRace => t!("menus-about-restart"),
        Id::JumpToSafeHouse => t!("menus-about-jump"),
        Id::QuitRaceToFreeRoam => t!("menus-about-free-roam"),
        Id::EndCoop => t!("menus-about-end-coop"),
        Id::Quit(_) => t!("menus-about-quit"),
        Id::SafeHouseResume => t!("menus-about-leave-house"),
        Id::SafeHouseBlacklist(_) => t!("menus-about-blacklist"),
        Id::SafeHouseCarSelect => t!("menus-about-car-select"),
        Id::SafeHouseRapSheet => t!("menus-about-rap-sheet"),
        Id::SafeHouseSave => t!("menus-about-save"),
        // Their names say it all.
        Id::Online | Id::Resume | Id::ResumeRace => String::new(),
    }
}

/// What a page of the options holds.
fn page(category: Category) -> String {
    match category {
        Category::Audio => t!("menus-about-audio"),
        Category::Video => t!("menus-about-video"),
        Category::Gameplay => t!("menus-about-gameplay"),
        Category::Player => t!("menus-about-player"),
        Category::Hud => t!("menus-about-hud"),
        Category::Discord => t!("menus-about-discord"),
        Category::Mods => t!("menus-about-mods"),
        Category::VideoAdvanced | Category::Controls | Category::CustomRace => String::new(),
    }
}

/// How a kind of race is won.
fn race(mode: Mode) -> String {
    match mode {
        Mode::Circuit => t!("menus-about-circuit"),
        Mode::Sprint => t!("menus-about-sprint"),
        Mode::Drag => t!("menus-about-drag"),
        Mode::Tollbooth => t!("menus-about-tollbooth"),
        Mode::Knockout => t!("menus-about-knockout"),
        Mode::SpeedTrap => t!("menus-about-speed-trap"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::icon_items::icons;
    use crate::frontend::icon_menu::Kind;

    #[test]
    fn every_entry_of_the_fixed_menus_has_a_line() {
        let menus = [
            Kind::Main,
            Kind::QuickRace,
            Kind::CustomRace,
            Kind::AliasManager,
            Kind::Categories { pause: false, mods: true },
        ];
        for icon in menus.into_iter().flat_map(icons) {
            assert!(!about(&icon).is_empty(), "{:?} says what it opens, or why it is greyed out", icon.id);
        }
    }
}
