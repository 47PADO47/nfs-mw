//! The number's page for a look that lays the garage out itself (`MenuStyle::Shop`, `ListScreen::Garage`): the values of the
//! open digit as rows, from 9 down so that up counts up as the package's arrows do, and the two digits as tabs.

use super::{Numbers, Page};
use crate::frontend::garage_ui::carousel::part_mark;
use crate::frontend::garage_ui::{chrome, details, finance};
use crate::frontend::logic::{Cx, Pick};
use crate::garage::menu_rows::Row;
use crate::i18n::t;
use crate::ui::theme::custom::menu::tabs::FIRST_TAB;
use crate::ui::theme::remastered::menu::layout::window_start;
use crate::ui::theme::{
    DEFAULT_ASPECT, EntryFlags, MenuEntry, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow,
};

/// The values of a digit, in the order of the rows.
const VALUES: [u8; 10] = [9, 8, 7, 6, 5, 4, 3, 2, 1, 0];

impl Numbers {
    pub(super) fn digit_page(&self) -> MenuList {
        let state = self.handle.0.lock().unwrap();
        let model = &state.model;
        let row = Row::Number(0);
        let standing = details::standing(model, row, row.options(model).1, &state.baseline, &state.cart);
        let mark = part_mark(standing);
        let money = finance::facts(Page::Numbers, model, &state.baseline, &state.cart, state.section);
        let price = match mark {
            PartMark::Installed => Vec::new(),
            _ => money.price,
        };
        let entry = |label: String, mark: PartMark, card: Option<PartCard>| MenuEntry {
            value: MenuValue::Part(PartRow { part: true, mark, card: card.map(Box::new), ..PartRow::default() }),
            flags: EntryFlags::ROW,
            ..MenuEntry::plain(label, true)
        };
        let refusal = chrome::notice(model);
        let (entries, selected) = match self.digits {
            [Some(tens), Some(ones)] => {
                let open = self.digits[self.active];
                let mut card = Some(PartCard {
                    name: format!("{tens}{ones}"),
                    refusal,
                    price,
                    wallet: money.wallet,
                    filters: vec![t!("garage-number-first"), t!("garage-number-second")],
                    filter: self.active,
                    ..PartCard::default()
                });
                let rows = VALUES.map(|value| match open == Some(value) {
                    true => entry(value.to_string(), mark, card.take()),
                    false => entry(value.to_string(), PartMark::None, None),
                });
                (rows.to_vec(), VALUES.iter().position(|value| open == Some(*value)).unwrap_or(0))
            }
            _ => {
                let card = PartCard { refusal, wallet: money.wallet, ..PartCard::default() };
                (vec![entry(t!("garage-number-none"), mark, Some(card))], 0)
            }
        };
        MenuList {
            title: Page::Numbers
                .heading_label(model)
                .and_then(crate::i18n::game)
                .unwrap_or_else(|| Page::Numbers.title()),
            message: String::new(),
            first: window_start(0, selected, entries.len()),
            entries,
            selected,
            hints: Vec::new(),
            style: MenuStyle::Shop,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    /// The pointer on a row or on a tab. Passing over a digit does not put it on the car, as with the parts.
    pub(super) fn pick_digit(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        if pick == Pick::Hover {
            return;
        }
        if let Some(tab) = row.checked_sub(FIRST_TAB) {
            self.active = tab.min(1);
            return self.refresh(cx);
        }
        if self.digits.iter().any(Option::is_none) {
            self.step(1);
            return self.refresh(cx);
        }
        let Some(value) = VALUES.get(row).copied() else { return };
        match self.digits[self.active] == Some(value) {
            true => self.accept(cx),
            false => {
                self.digits[self.active] = Some(value);
                self.preview();
            }
        }
        self.refresh(cx);
    }
}
