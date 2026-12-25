//! The track list for a look that lays it out itself (`MenuStyle::Tracks`): the tracks as rows, the regions over them,
//! and the map and the facts of the selected track beside them.

use super::{Mode, TrackSelect, state, unlock_sentence};
use crate::frontend::custom_race::region::Filter;
use crate::frontend::logic::{Cx, Pick};
use crate::i18n::t;
use crate::ui::theme::custom::menu::shop::FIRST_FILTER;
use crate::ui::theme::{
    CarFact, DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow,
};
use crate::ui::{Text, UiAssets};

/// The package's captions of the length and of the record, which a kind of race with a record of its own renames.
const LENGTH_LABEL: u32 = 0xC7BF_51EF;
const BEST_LABEL: u32 = 0x5D40_B809;

/// How long the route is and the player's best on it.
pub(super) fn facts(mode: Mode, length: String, record: String) -> Vec<CarFact> {
    let fact = |label: u32, value: String| {
        let name = Text::Game(label).resolve().unwrap_or_default();
        CarFact { name, value, short: false }
    };
    vec![fact(LENGTH_LABEL, length), fact(mode.record_label().unwrap_or(BEST_LABEL), record)]
}

/// The regions the list steps through, from the first on.
pub(super) fn regions(palmont: bool) -> Vec<Filter> {
    let first = Filter::ALL.step(true, palmont);
    let next = |filter: &Filter| (*filter != Filter::ALL).then(|| filter.step(true, palmont));
    std::iter::successors(Some(first), next).collect()
}

impl TrackSelect {
    fn regions(&self) -> Vec<Filter> {
        regions(self.board.as_ref().is_some_and(|board| board.has_palmont()))
    }

    pub(super) fn page(&self, assets: &UiAssets) -> MenuList {
        let (mode, filter) = state::with(|s| (s.mode, s.filter));
        let entries = self.list.iter().zip(&self.names).enumerate().map(|(i, (listed, name))| {
            let mark = match listed.locked {
                true => PartMark::Locked,
                false => PartMark::None,
            };
            let card = (i == self.at).then(|| Box::new(self.card(assets, filter)));
            let value = MenuValue::Part(PartRow { part: true, mark, card, ..PartRow::default() });
            MenuEntry { value, ..MenuEntry::plain(name.clone(), !listed.locked) }
        });
        let mut entries: Vec<MenuEntry> = entries.collect();
        // The regions hang on the selected row, so a region without races has a row that says so.
        if entries.is_empty() && self.board.is_some() {
            let card = Some(Box::new(self.card(assets, filter)));
            let value = MenuValue::Part(PartRow { card, ..PartRow::default() });
            entries.push(MenuEntry { value, ..MenuEntry::plain(t!("menus-tracks-empty"), false) });
        }
        MenuList {
            title: Text::Game(mode.track_title()).resolve().unwrap_or_default(),
            message: String::new(),
            entries,
            selected: self.at,
            first: self.first,
            hints: Vec::new(),
            style: MenuStyle::Tracks,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    /// The selected track: its map where the view is now, its facts, and what opens it while it is locked.
    fn card(&self, assets: &UiAssets, filter: Filter) -> PartCard {
        let regions = self.regions();
        let card = PartCard {
            filter: regions.iter().position(|region| *region == filter).unwrap_or(0),
            filters: regions.iter().map(|region| region.name().resolve().unwrap_or_default()).collect(),
            ..PartCard::default()
        };
        let Some((track, listed)) = self.current() else { return card };
        let loaded = assets.texture(track.map_texture).is_some();
        PartCard {
            name: self.names.get(self.at).cloned().unwrap_or_default(),
            refusal: listed.locked.then(|| unlock_sentence(track)).filter(|why| !why.is_empty()),
            price: self.facts.clone(),
            map: loaded.then(|| MenuIcon { texture: track.map_texture, uv: self.zoom.now().uv() }),
            ..card
        }
    }

    /// The pointer is over, or pressed, a track or a region.
    pub(super) fn pick(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        let pressed = matches!(pick, Pick::Press(..));
        if let Some(region) = row.checked_sub(FIRST_FILTER) {
            let Some(region) = self.regions().get(region).copied().filter(|_| pressed) else { return };
            crate::audio::menu::request(blackbox_feng::ids::PAD_RIGHT);
            // The open one may be the only one there is room for: a press goes on to the next.
            if state::with(|s| s.filter) == region {
                return self.step_region(cx, true);
            }
            let keep = self.current().map(|(track, _)| track.name.clone());
            state::with(|s| s.filter = region);
            return self.rebuild(cx, keep);
        }
        if row >= self.list.len() {
            return;
        }
        if row != self.at {
            self.at = row;
            self.refresh(cx);
        }
        if pressed {
            cx.press_sound(|cx| self.accept(cx));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_regions_end_with_all_of_them() {
        assert_eq!(regions(false).len(), 4);
        assert_eq!(regions(true).len(), 5);
        assert_eq!(regions(true).last(), Some(&Filter::ALL));
        assert!(regions(true).contains(&Filter::PALMONT) && !regions(false).contains(&Filter::PALMONT));
    }

    #[test]
    fn a_track_tells_its_length_and_the_best_on_it() {
        let facts = facts(Mode::Circuit, "4.2 km".into(), "0.00".into());
        assert_eq!(facts.iter().map(|fact| fact.value.as_str()).collect::<Vec<_>>(), ["4.2 km", "0.00"]);
        assert!(facts.iter().all(|fact| !fact.short));
    }
}
