//! The cart for a look that lays it out itself (`MenuStyle::Shop`): what is in it as rows with their prices, and the
//! money. An item that was taken out stays on the page, dimmed, until the player leaves it.

use super::{Cart, Cx, names, rows};
use crate::frontend::garage_ui::{State, chrome, finance};
use crate::frontend::logic::{ListScreen, Pick};
use crate::garage::menu_rows::Row;
use crate::i18n::{fmt::grouped, t};
use crate::ui::theme::remastered::menu::layout::window_start;
use crate::ui::theme::{
    CarFact, DEFAULT_ASPECT, EntryFlags, MenuEntry, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow,
};
use nfsmw_data::car::customization::Category;

/// How many rows stay above the selected one in a cart longer than the screen.
const ABOVE: usize = 4;

impl Cart {
    /// Whether the look in use draws the cart itself.
    pub(super) fn takes_list(cx: &Cx) -> bool {
        cx.screen_list_look(ListScreen::Garage)
    }

    pub(super) fn cart_page(&self) -> MenuList {
        let state = self.handle.0.lock().unwrap();
        let mut entries: Vec<_> = self.rows.iter().enumerate().map(|(i, row)| self.item(i, *row, &state)).collect();
        if entries.is_empty() {
            entries.push(MenuEntry::plain(t!("garage-cart-empty"), false));
        }
        MenuList {
            title: self.page.title_label(&state.model).and_then(crate::i18n::game).unwrap_or_else(|| t!("garage-cart")),
            message: String::new(),
            first: window_start((self.picked + 1).saturating_sub(ABOVE), self.picked, entries.len()),
            entries,
            selected: self.picked,
            hints: Vec::new(),
            style: MenuStyle::Shop,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    fn item(&self, at: usize, row: Row, state: &State) -> MenuEntry {
        let bought = rows::active(&state.model, &state.cart, row);
        let (price, back) = price(row, state).unzip();
        let label = names::label(row, &state.model, &state.cart);
        let card = (at == self.picked).then(|| {
            let money = finance::facts(self.page, &state.model, &state.baseline, &state.cart, state.section);
            let (kind, name) = label.split_once(": ").unwrap_or(("", &label));
            let fact = |name: String, value: u32| CarFact { name, value: grouped(i64::from(value)), short: false };
            let back = back.filter(|back| *back > 0).map(|back| fact(t!("garage-trade-in"), back));
            Box::new(PartCard {
                name: name.to_owned(),
                lines: Some(kind.to_owned()).filter(|kind| !kind.is_empty()).into_iter().collect(),
                refusal: chrome::notice(&state.model),
                price: back.into_iter().chain(price.map(|price| fact(t!("garage-price"), price))).collect(),
                wallet: money.wallet,
                ..PartCard::default()
            })
        });
        let mark = match bought {
            true => PartMark::InCart,
            false => PartMark::None,
        };
        let price = price.map(|price| grouped(i64::from(price))).unwrap_or_default();
        let value = MenuValue::Part(PartRow { part: true, mark, price, card, ..PartRow::default() });
        MenuEntry { label, enabled: bought, value, icon: None, flags: EntryFlags::ROW }
    }

    /// The pointer on an item selects it; a press puts it in the cart or takes it out.
    pub(super) fn pick_item(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        if row >= self.rows.len() || self.handle.model().preview_loading {
            return;
        }
        self.picked = row;
        if matches!(pick, Pick::Press(..)) {
            self.toggle();
        }
        self.refresh(cx);
    }
}

/// What an item costs, and what the part it replaces brings back. The backroom takes markers and names no price.
fn price(row: Row, state: &State) -> Option<(u32, u32)> {
    if !state.model.shop || state.model.backroom {
        return None;
    }
    let item = state.model.pricing.as_ref()?.item(row, &state.cart, &state.baseline, state.model.selected()?, false);
    let item = item.ok()?;
    let sold = matches!(row, Row::Part(part) if Category::MODELS.contains(&part));
    Some((item.cost, if sold { item.trade_in } else { 0 }))
}
