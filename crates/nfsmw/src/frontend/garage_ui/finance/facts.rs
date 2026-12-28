//! The garage's money as facts, for a look that lays the pages out itself (`carousel/page.rs`).

use super::{Frame, Page, Section, frame};
use crate::garage::{Model, Selection};
use crate::i18n::{fmt::grouped, t};
use crate::ui::theme::CarFact;

/// The money on a page: the player's, and the price of the part it shows.
pub(in crate::frontend::garage_ui) struct Facts {
    pub wallet: Vec<CarFact>,
    pub price: Vec<CarFact>,
}

pub(in crate::frontend::garage_ui) fn facts(
    page: Page,
    model: &Model,
    baseline: &Selection,
    cart: &Selection,
    section: Option<Section>,
) -> Facts {
    if !model.shop {
        return Facts { wallet: Vec::new(), price: Vec::new() };
    }
    let frame = frame(page, model, baseline, cart, section);
    match model.backroom {
        true => backroom(&frame),
        false => shop(&frame),
    }
}

fn fact(name: String, value: i64, short: bool) -> CarFact {
    CarFact { name, value: grouped(value), short }
}

fn shop(frame: &Frame) -> Facts {
    let cash = frame.cash.map(i64::from);
    let above = |price: i64| cash.is_some_and(|cash| price > cash);
    let cart = frame.totals.map(|totals| totals.net).filter(|net| *net != 0);
    let wallet = [
        cart.map(|net| fact(t!("garage-cart"), net, above(net))),
        cash.map(|cash| fact(t!("garage-cash"), cash, false)),
    ];
    let price = frame.selected.map(|(cost, back)| (i64::from(cost), i64::from(back)));
    let price = [
        price.filter(|(_, back)| *back > 0).map(|(_, back)| fact(t!("garage-trade-in"), back, false)),
        price.map(|(cost, back)| fact(t!("garage-price"), cost, above(cost - back))),
    ];
    Facts { wallet: wallet.into_iter().flatten().collect(), price: price.into_iter().flatten().collect() }
}

/// The backroom takes markers: how many the player has for this page, and how many the cart takes.
fn backroom(frame: &Frame) -> Facts {
    let cart = frame.totals.map(|totals| totals.markers as i64).filter(|markers| *markers > 0);
    // A page of one kind of part counts the markers for it, the cart those of its whole section.
    let (label, have) = match frame.marker_rows.is_empty() {
        true => (crate::i18n::game(frame.marker_label), frame.available),
        false => (None, frame.markers),
    };
    let label = label.unwrap_or_else(|| t!("garage-markers"));
    let counted = frame.marker_label != 0 || !frame.marker_rows.is_empty();
    let wallet = [
        cart.map(|markers| fact(t!("garage-cart"), markers, markers > i64::from(frame.markers))),
        counted.then(|| fact(label, i64::from(have), false)),
    ];
    Facts { wallet: wallet.into_iter().flatten().collect(), price: Vec::new() }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::garage::pricing::Totals;

    #[test]
    fn a_price_above_the_cash_and_a_cart_above_it_are_short() {
        let totals = Totals { cost: 9_000, trade_in: 1_000, net: 8_000, markers: 0 };
        let frame =
            Frame { cash: Some(5_000), selected: Some((6_500, 1_000)), totals: Some(totals), ..Frame::default() };
        let facts = shop(&frame);
        let short: Vec<bool> = facts.wallet.iter().chain(&facts.price).map(|fact| fact.short).collect();
        assert_eq!(short, [true, false, false, true], "cart, cash, trade-in, price: {:?}", facts.wallet);
        let paid = shop(&Frame { cash: Some(5_500), totals: None, ..frame });
        assert!(paid.wallet.len() == 1 && !paid.price[1].short, "the trade-in pays the rest");
    }

    #[test]
    fn the_backroom_counts_markers_and_names_no_price() {
        let totals = Totals { markers: 2, ..Totals::default() };
        let facts = backroom(&Frame { totals: Some(totals), markers: 1, available: 1, ..Frame::default() });
        assert!(facts.price.is_empty() && facts.wallet.len() == 1 && facts.wallet[0].short);
    }
}
