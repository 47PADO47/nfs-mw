//! The views a page is divided into: the families of spoilers, the finishes of paint, the regions of a race list. They
//! travel with the page's hints ([`HintPlace`]), so a theme draws them as a row of tabs between the keys that go through
//! them, and a click finds them where they are drawn.

use super::{HintPlace, MenuHint, MenuList, MenuValue};
use crate::input::Action;
use crate::ui::prompts::Prompt;

/// The views of a page, and which one is open.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Tabs {
    pub names: Vec<String>,
    pub open: usize,
    /// Whether they stop at the first and the last. The others go round.
    pub stops: bool,
}

impl Tabs {
    /// The views the page `list` says it has: those over a list of parts or races, the lists of a car
    /// select, or the racers of a results page. One view
    /// is no choice.
    pub fn of(list: &MenuList) -> Option<Self> {
        let tabs = match &list.entries.get(list.selected)?.value {
            MenuValue::Part(row) => {
                let card = row.card.as_ref()?;
                Self { names: card.filters.clone(), open: card.filter, stops: card.filters_stop }
            }
            MenuValue::Headline(headline) => {
                Self { names: headline.racers.clone(), open: headline.racer, stops: false }
            }
            MenuValue::Car(card) => Self { names: card.tabs.clone(), open: card.tab, stops: false },
            _ => return None,
        };
        (tabs.names.len() > 1).then_some(tabs)
    }

    /// The tabs between the keys to the one before and the one after, as hints of the page.
    pub fn hints(self, [before, after]: [(Prompt, Action); 2]) -> Vec<MenuHint> {
        let last = self.names.len().saturating_sub(1);
        let key = |(prompt, action): (Prompt, Action), end: usize| MenuHint {
            keys: vec![prompt],
            label: String::new(),
            action: Some(action),
            place: HintPlace::TabKey { live: !self.stops || self.open != end },
        };
        let tab = |(i, name): (usize, &String)| MenuHint {
            keys: Vec::new(),
            label: name.clone(),
            action: None,
            place: HintPlace::Tab { open: i == self.open },
        };
        let first = key(before, 0);
        std::iter::once(first).chain(self.names.iter().enumerate().map(tab)).chain([key(after, last)]).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hints(open: usize, stops: bool) -> Vec<MenuHint> {
        let names = ["Stock", "Street", "Pro"].map(String::from).to_vec();
        let key = |name: &str, action| (Prompt::Key(name.into()), action);
        Tabs { names, open, stops }.hints([key("Q", Action::MenuTriggerLeft), key("E", Action::MenuTriggerRight)])
    }

    #[test]
    fn the_tabs_stand_between_their_keys() {
        let hints = hints(1, false);
        let labels: Vec<_> = hints.iter().map(|hint| hint.label.as_str()).collect();
        assert_eq!(labels, ["", "Stock", "Street", "Pro", ""]);
        assert_eq!(hints[2].place, HintPlace::Tab { open: true });
        assert_eq!((hints[0].action, hints[4].action), (Some(Action::MenuTriggerLeft), Some(Action::MenuTriggerRight)));
    }

    #[test]
    fn a_key_with_nothing_further_is_not_live() {
        let live = |hints: &[MenuHint]| [&hints[0], &hints[4]].map(|key| key.place == HintPlace::TabKey { live: true });
        assert_eq!(live(&hints(0, true)), [false, true]);
        assert_eq!(live(&hints(2, true)), [true, false]);
        assert_eq!(live(&hints(2, false)), [true, true], "the others go round");
    }
}
