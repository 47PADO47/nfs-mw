//! The line of keys at the foot of a Custom page: one order for every page, and the word a question has for its choice.
//! The other looks keep the order of the original's packages.

use crate::frontend::prompts::HintLabel;
use crate::input::Action;
use crate::ui::theme::{MenuHint, MenuList, MenuStyle};

/// Puts the hints in the order every Custom page has: what the selected row does, the page's other keys as they were, and
/// the way out at the end, where the line stands still when the keys before it change.
pub(in crate::frontend) fn in_order(hints: &mut [MenuHint]) {
    hints.sort_by_key(|hint| match hint.action {
        Some(Action::MenuAccept) => 0,
        Some(Action::MenuQuit) => 2,
        Some(Action::MenuBack) => 3,
        _ => 1,
    });
}

/// What the accept key says on `list`. Over answers to choose from it says Select: "Accept" beside a selected Decline or
/// No would say the opposite of what the key does.
pub(super) fn accept_word(list: &MenuList) -> HintLabel {
    let answers = match list.style {
        MenuStyle::Event => true,
        MenuStyle::Dialog => list.entries.len() > 1 && !list.has_values(),
        _ => false,
    };
    match answers {
        true => HintLabel::Select,
        false => HintLabel::Accept,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::logic::Footer;
    use crate::frontend::prompts::hint_set;
    use crate::input::{Bindings, InputDevice};
    use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry};

    fn order(name: &str, footer: Footer) -> Vec<Option<Action>> {
        let mut hints: Vec<MenuHint> = hint_set(name, footer, &Bindings::default(), InputDevice::Xbox)
            .into_iter()
            .map(|(keys, label, action)| MenuHint { keys, label: label.text(), action, ..MenuHint::default() })
            .collect();
        in_order(&mut hints);
        hints.into_iter().map(|hint| hint.action).collect()
    }

    #[test]
    fn accept_comes_first_and_the_way_out_last_whatever_the_package_says() {
        let footers = [
            Footer::Standard,
            Footer::BackAccept,
            Footer::Defaults,
            Footer::Tutorial,
            Footer::CarSelect,
            Footer::PauseMap,
            Footer::RivalReady,
            Footer::ControlsPages,
            Footer::GarageMain { shop: true },
            Footer::GarageCart { active: true },
            Footer::Jukebox { reorder: false, has_songs: true },
            Footer::SmsInbox { has_messages: true, reading: false },
            Footer::ChallengeSeries { can_accept: true, has_tutorial: true },
        ];
        for footer in footers {
            let shown = order("page.fng", footer);
            assert_eq!(shown.first(), Some(&Some(Action::MenuAccept)), "{footer:?}");
            assert_eq!(shown.last(), Some(&Some(Action::MenuBack)), "{footer:?}");
        }
        assert_eq!(order("page.fng", Footer::Unplugged), [Some(Action::MenuStart), Some(Action::MenuBack)]);
    }

    #[test]
    fn clearing_the_route_does_not_take_the_place_of_the_way_out() {
        let mut hints = [Action::MenuBack, Action::MenuButton2, Action::MenuQuit, Action::MenuAccept]
            .map(|action| MenuHint { action: Some(action), ..MenuHint::default() });
        in_order(&mut hints);
        let shown = hints.map(|hint| hint.action.expect("each has one"));
        assert_eq!(shown, [Action::MenuAccept, Action::MenuButton2, Action::MenuQuit, Action::MenuBack]);
    }

    #[test]
    fn a_choice_of_answers_is_selected_and_a_notice_accepted() {
        let word = |style, labels: &[&str]| {
            accept_word(&MenuList {
                title: String::new(),
                message: String::new(),
                entries: labels.iter().map(|label| MenuEntry::plain((*label).to_owned(), true)).collect(),
                selected: 0,
                first: 0,
                hints: Vec::new(),
                style,
                nudge: None,
                scroll: 0.0,
                aspect: DEFAULT_ASPECT,
            })
        };
        assert_eq!(word(MenuStyle::Event, &["Accept", "Decline"]), HintLabel::Select);
        assert_eq!(word(MenuStyle::Dialog, &["Yes", "No"]), HintLabel::Select);
        assert_eq!(word(MenuStyle::Dialog, &["OK"]), HintLabel::Accept, "one answer is no choice");
        assert_eq!(word(MenuStyle::Main, &["Career", "Quick Race"]), HintLabel::Accept);
    }
}
