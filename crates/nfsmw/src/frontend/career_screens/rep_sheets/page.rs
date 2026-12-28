//! A sheet for a look that lays it out itself (`MenuStyle::Tracks`): the entries as rows with their pictures and marks, and
//! beside them the map and the facts of the selected one, which each kind of sheet gives as a card.

use super::super::rival_card;
use super::{Sheet, Status};
use crate::ui::theme::{
    CarFact, DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow,
};
use crate::ui::{Text, UiAssets};

/// A fact under a game label.
pub(super) fn fact(label: u32, value: String) -> CarFact {
    CarFact { name: super::common::game_text(label), value, short: false }
}

impl Sheet {
    /// How an entry stands with the player. A race is won, a milestone is done.
    fn mark(&self, at: usize) -> PartMark {
        match (self.page.status(at), self.kind) {
            (Status::Locked, _) => PartMark::Locked,
            (Status::Open, _) => PartMark::None,
            (Status::Done, super::Kind::Race) => PartMark::Won,
            (Status::Done, _) => PartMark::Done,
        }
    }

    fn card(&self, assets: &UiAssets) -> PartCard {
        let map = self.page.map(self.at).filter(|(texture, _)| assets.texture(*texture).is_some());
        PartCard {
            map: map.map(|(texture, _)| MenuIcon { texture, uv: self.zoom.now().uv() }),
            pin: self.page.pin(self.at),
            wallet: rival_card::wallet(),
            ..self.page.card(self.at, self.metric)
        }
    }

    pub(super) fn rows(&self, assets: &UiAssets) -> MenuList {
        let entry = |at: usize| {
            let mark = self.mark(at);
            let card = (at == self.at).then(|| Box::new(self.card(assets)));
            MenuEntry {
                value: MenuValue::Part(PartRow { part: true, mark, card, ..PartRow::default() }),
                icon: self.page.icon(at).map(|texture| MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] }),
                ..MenuEntry::plain(self.page.name(at), mark != PartMark::Locked)
            }
        };
        MenuList {
            title: Text::Game(self.page.heading()).show(),
            message: String::new(),
            entries: (0..self.len()).map(entry).collect(),
            selected: self.at,
            first: self.first,
            hints: Vec::new(),
            style: MenuStyle::Tracks,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }
}
