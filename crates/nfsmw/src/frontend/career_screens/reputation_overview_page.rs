//! The overview for a look that lays it out itself (`MenuStyle::Tracks`): the rival beside the sheets, and the rivals the
//! page can be turned to over them.

use blackbox_text::label_hash;
use nfsmw_career::settings::FIRST_RIVAL_STAGE;

use super::super::blacklist::{game_text, rival_key};
use super::super::rival_card;
use super::{Entry, Overview, read};
use crate::frontend::logic::{Cx, Pick};
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow};
use crate::ui::{Text, UiAssets};

impl Overview {
    /// The rivals the page can be turned to, from rival 15 to the career's own.
    fn rivals(&self) -> impl Iterator<Item = u8> {
        (self.low..=FIRST_RIVAL_STAGE).rev()
    }

    /// The page: the sheets and the challenge as rows, the rival on the selected one's card.
    pub(super) fn page(&self, assets: &UiAssets) -> MenuList {
        let text = |label: u32| Text::Game(label).resolve().unwrap_or_default();
        let entry = |(i, (entry, enabled)): (usize, (Entry, bool))| {
            let label = match entry {
                Entry::Sheet(sheet) => sheet.label(),
                Entry::Challenge => 0x3bf2_cf8c,
            };
            let mark = match enabled {
                true => PartMark::None,
                false => PartMark::Locked,
            };
            let card = (i == self.cursor).then(|| Box::new(self.card(assets)));
            MenuEntry {
                value: MenuValue::Part(PartRow { part: true, mark, card, ..PartRow::default() }),
                ..MenuEntry::plain(text(label), enabled)
            }
        };
        let entries = self.list_entries().into_iter().enumerate().map(entry).collect();
        let template = text(label_hash("TITLE_BLACKLIST_NUMBER"));
        let title = blackbox_text::printf::fill(&template, &[self.shown.to_string().as_str()]);
        MenuList {
            title,
            message: String::new(),
            entries,
            selected: self.cursor,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Tracks,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    fn card(&self, assets: &UiAssets) -> PartCard {
        let panel = read(self.shown);
        let mut rival = rival_card::sheet(assets, self.shown, panel.is_some_and(|panel| panel.defeated));
        rival.words = game_text(&rival_key(self.shown, "CHALLENGE"));
        rival.columns = rival_card::columns();
        rival.needs = panel.as_ref().map(rival_card::needs).unwrap_or_default();
        // One rival is nothing to turn to.
        let filters = match self.low == FIRST_RIVAL_STAGE {
            true => Vec::new(),
            false => self.rivals().map(|bin| game_text(&rival_key(bin, "NAME"))).collect(),
        };
        PartCard {
            filter: self.rivals().position(|bin| bin == self.shown).unwrap_or(0),
            filters,
            wallet: rival_card::wallet(),
            rival: Some(Box::new(rival)),
            ..PartCard::default()
        }
    }

    /// The pointer pressed the `at`th rival over the rows. The open one may be the only one there is room for: a press
    /// goes on to the next.
    pub(super) fn pick_rival(&mut self, cx: &mut Cx, at: usize, pick: Pick) {
        let Some(bin) = self.rivals().nth(at).filter(|_| matches!(pick, Pick::Press(..))) else { return };
        crate::audio::menu::request(blackbox_feng::ids::PAD_RIGHT);
        if bin == self.shown {
            return self.step_rival(cx, false);
        }
        self.shown = bin;
        self.fill_rival(cx);
        self.fill_panel(cx);
        self.keep_cursor();
    }
}
