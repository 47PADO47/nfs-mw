//! The series for a look that lays it out itself (`MenuStyle::Tracks`): the events as one column, each with its place in
//! the series, the picture of its kind and its mark, and the map and the words of the selected one beside them.

use super::{ChallengeSeries, Entry, texts};
use crate::frontend::logic::{Cx, Pick};
use crate::ui::theme::{
    DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow,
};
use crate::ui::{Text, UiAssets};

/// The page's title: the main menu's name of it, "Challenge Series".
const TITLE: u32 = 0xCC8C_B746;

impl ChallengeSeries {
    /// How an event stands with the player.
    fn standing(&self, entry: &Entry) -> PartMark {
        match (self.locked(entry), self.progress.is_won(&entry.event)) {
            (true, _) => PartMark::Locked,
            (false, true) => PartMark::Won,
            (false, false) => PartMark::None,
        }
    }

    pub(super) fn page(&self, assets: &UiAssets) -> MenuList {
        let events = self.board.as_ref().map_or(&[][..], |board| &board.entries[..]);
        let row = |(i, event): (usize, &Entry)| {
            let mark = self.standing(event);
            let name = header(event);
            let card = (i == self.grid.current).then(|| Box::new(self.card(assets, event, &name, mark)));
            MenuEntry {
                value: MenuValue::Part(PartRow { part: true, mark, card, ..PartRow::default() }),
                icon: Some(MenuIcon { texture: event.kind.icon(), uv: [0.0, 0.0, 1.0, 1.0] }),
                ..MenuEntry::plain(format!("{:02}  {name}", i + 1), mark != PartMark::Locked)
            }
        };
        MenuList {
            title: Text::Game(TITLE).resolve().unwrap_or_default(),
            message: String::new(),
            entries: events.iter().enumerate().map(row).collect(),
            selected: self.grid.current,
            first: self.first,
            hints: Vec::new(),
            style: MenuStyle::Tracks,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    fn card(&self, assets: &UiAssets, event: &Entry, name: &str, mark: PartMark) -> PartCard {
        let loaded = assets.texture(event.map_texture).is_some();
        let locked = mark == PartMark::Locked;
        PartCard {
            name: name.to_owned(),
            lines: vec![texts::description(event)],
            refusal: locked.then(|| texts::locked_line(self.grid.current).text()),
            map: loaded.then(|| MenuIcon { texture: event.map_texture, uv: self.zoom.now().uv() }),
            ..PartCard::default()
        }
    }

    /// The pointer is over, or pressed, an event.
    pub(super) fn pick(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        if self.leaving || self.board.as_ref().is_none_or(|board| row >= board.len()) {
            return;
        }
        let by = row as isize - self.grid.current as isize;
        self.choose(cx, |grid| grid.along(by));
        if matches!(pick, Pick::Press(..)) {
            cx.press_sound(|cx| self.press(cx));
        }
    }
}

/// The name of an event.
fn header(event: &Entry) -> String {
    Text::Game(texts::header_label(event.tag)).resolve().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::frontend::challenge_series::board::Board;
    use crate::frontend::challenge_series::kinds::Kind;
    use crate::frontend::challenge_series::progress::Progress;
    use crate::frontend::challenge_series::view::Crop;

    fn event(key: u32, open: bool) -> Entry {
        Entry {
            key,
            name: String::new(),
            event: format!("19.8.{key}"),
            kind: Kind::Race,
            tag: key as i32,
            goal: 60.0,
            open_at_start: open,
            unlocks: Vec::new(),
            crop: Crop::WHOLE,
            map_texture: 0,
        }
    }

    #[test]
    fn the_events_stand_in_one_column_with_their_marks() {
        let board = Arc::new(Board { entries: vec![event(1, true), event(2, false)] });
        let mut series = ChallengeSeries::with(board, Progress::default());
        series.grid = super::super::Grid::new(4, 3, 2);
        series.grid.select(1);
        let list = series.page(&UiAssets::empty());
        assert_eq!((list.entries.len(), list.selected), (2, 1));
        assert!(list.entries[0].enabled && !list.entries[1].enabled);
        assert!(list.entries[1].label.starts_with("02"));
        let MenuValue::Part(row) = &list.entries[1].value else { panic!("{:?}", list.entries[1]) };
        assert_eq!(row.mark, PartMark::Locked);
        assert!(row.card.is_some());
    }
}
