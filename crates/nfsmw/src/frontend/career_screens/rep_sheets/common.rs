//! What the sheets share when they write a package: texts, the in-game title and the bounty and cash ticker.
//!
//! The safe-house packages name a text object. Their in-game twins name a group with the text and its shadow instead.

use super::Kind;
use crate::career::CareerHandle;
use crate::frontend::career_screens::safehouse_menu::money_text;
use crate::frontend::logic::Cx;
use crate::ui::Text;

/// The title group of the in-game twins.
pub(super) const TITLE: u32 = 0xBDE8_2FCC;
/// The panel that holds the ticker in the safe-house packages.
const TICKER: u32 = 0xFB80_CDAC;
const TICKER_BOUNTY: u32 = 0xB514_E2D8;
pub(super) const TICKER_CASH: u32 = 0xF91A_59F6;
/// Every object a page of the in-game twins shares.
#[cfg(test)]
pub(super) const USED_IN_GAME: [u32; 3] = [TITLE, TICKER_BOUNTY, TICKER_CASH];
/// Language labels of the two ticker lines.
const BOUNTY_LABEL: u32 = 0xCE6B_99B1;
const CASH_LABEL: u32 = 0x073B_79E0;

pub(super) fn game_text(label: u32) -> String {
    Text::Game(label).resolve().unwrap_or_default()
}

/// Writes `text` into the text object `name`, or into every text of the group `name`.
pub(super) fn write(cx: &mut Cx, name: u32, text: &str) {
    cx.text_object(name, text);
    cx.text_group(name, text);
}

/// The language label of an in-game sheet's title.
pub(super) fn title_label(kind: Kind) -> u32 {
    blackbox_text::label_hash(match kind {
        Kind::Race => "BL_REP_RACE_EVENTS",
        Kind::Milestones => "PRP_HEADER_MILESTONES",
        Kind::Bounty => "TIP_BOUNTY_HEADER",
    })
}

pub(super) fn title(cx: &mut Cx, kind: Kind) {
    cx.text_group(TITLE, &game_text(title_label(kind)));
}

/// The career's bounty and cash.
pub(super) fn ticker(cx: &mut Cx) {
    let Some((bounty, cash)) = CareerHandle::shared().with(|c| (c.stable.total_bounty(), c.cash())) else { return };
    cx.hide(TICKER, false);
    cx.text_group(TICKER_BOUNTY, &format!("{} {}", game_text(BOUNTY_LABEL), money_text(bounty)));
    cx.text_group(TICKER_CASH, &format!("{} {}", game_text(CASH_LABEL), money_text(u64::from(cash))));
}
