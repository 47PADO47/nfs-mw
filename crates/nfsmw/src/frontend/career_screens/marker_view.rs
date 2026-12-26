//! The installed marker screen has independently animated groups, images and a cursor.
use super::*;
use crate::frontend::ids::{SCRIPT_HIGHLIGHT, SCRIPT_UNHIGHLIGHT};
use crate::ui::theme::{MenuIcon, MenuValue, PartCard, PartMark, PartRow};
use blackbox_feng::ObjectRef;

const SLOT: u32 = 0x47df_0e1d;
const BUTTON: u32 = 0xcda0_a66b;
const TITLE: u32 = 0x4960_f369;
const HELP: u32 = 0xeb0a_8abd;
const COUNT: u32 = 0x5fc2_3571;
/// The text over the cards: how many may be turned (`%d`) of whose markers (`%s`).
const PROMPT: u32 = 0xae5b_c899;
/// The text over the places with something new.
const NEW_ITEMS: u32 = 0xf3fe_02f5;
/// The pictures of the places with something new, in the order of `MarkersLogic::unlocks`, and the names of the shop's.
const NEW_PICTURES: [u32; 4] = [0x91d3_a6ba, 0x6e0c_a66c, 0x3987_d054, 0x3e31_ba56];
const SHOP_NAMES: [u32; 3] = [0x055d_ce1a, 0xbaef_8282, 0xbfa7_d7c4];
/// The congratulations of the opening.
const CONGRATULATIONS: u32 = 0x794e_4c49;
/// The scripts of a card: its turn, and how it stands afterwards, selected and not.
const TURN: u32 = 0x0015_970a;
const TURNED_HIGHLIGHT: u32 = 0x6b71_8fa1;
const TURNED_UNHIGHLIGHT: u32 = 0xc5de_cc84;
/// The script a card's group plays when the cards come up.
const CARDS_COME: u32 = 0x5079_c8f8;

/// Whether the package has begun to bring up the cards.
pub(super) fn cards_come(cx: &Cx) -> bool {
    cx.object(SLOT).is_some_and(|slot| cx.rt.script_of(slot) == Some(CARDS_COME))
}

fn face(reward: &Reward) -> (u32, u32, u32) {
    match reward.part {
        Some(1..=7) => (0xc61c_8d3a, 0x946f_d2ef, 0x734a_54cd),
        Some(8..=12) => (0x7327_2ed2, 0x4f79_90c7, 0x2d07_8425),
        Some(_) => (0xe69d_4f7c, 0x4d3b_f011, 0xdc88_4f2f),
        None => (0xbdaa_5794, 0x9d8d_cee9, 0x015b_ce87),
    }
}

/// Installed icon and help identifiers for the revealed reward, indexed by marker kind.
fn revealed(reward: &Reward) -> Option<(u32, u32)> {
    let kind = reward.part.or(reward.kind.map(u32::from))?;
    Some(match kind {
        1 => (0x4887_f351, 0x862b_fa1b),
        2 => (0x4f42_4e0f, 0x8ce6_54d9),
        3 => (0x6fea_04c8, 0x081c_7393),
        4 => (0x8e28_4227, 0xe684_e82e),
        5 => (0x0019_0eb6, 0x87cc_517e),
        6 => (0x7373_f1ef, 0x0bae_16d7),
        7 => (0xd142_d3e3, 0x54c7_4a2d),
        8 => (0xaf39_3dba, 0x44e9_d2f9),
        9 => (0xf375_276e, 0x0ba7_9b6d),
        10 => (0xc51a_4f62, 0x649b_4fa1),
        11 => (0xc194_91cc, 0x0bac_fd7e),
        12 => (0x25a4_375e, 0xbf1f_2090),
        13 => (0x8ba6_02fc, 0x081c_5ac4),
        14 => (0xd35f_04c0, 0xb437_a788),
        15 => (0xa913_5927, 0x0000_0000),
        16 => (0x0db8_9e17, 0x0000_0000),
        17 => (0x28d4_fe33, 0x7b00_67dd),
        18 => (0x67e2_461d, 0x163b_17cd),
        19 => (0x28d1_28d2, 0x0ba4_a282),
        20 => (0xb06c_3d98, 0x5beb_005f),
        21 => (0x189f_4ef0, 0xfdbf_abe4),
        _ => return None,
    })
}

/// The texture a card shows: its kind's, or the marker's once it is turned over.
fn icon(card: &Card) -> u32 {
    revealed(&card.reward).filter(|_| card.shown).map_or(face(&card.reward).0, |marker| marker.0)
}

impl MarkersLogic {
    /// The text over the cards.
    fn prompt(&self) -> String {
        let text = crate::i18n::game_or_error;
        let remaining = PICKS.min(self.deck.cards.len()) - self.deck.picks;
        let alias = text(label_hash(&super::super::blacklist::rival_key(self.rival, "AKA")));
        text(PROMPT).replace("%d", &remaining.to_string()).replace("%s", &alias)
    }

    /// The name of what the cursor is on, and what it does.
    fn words(&self) -> (String, String) {
        let text = crate::i18n::game_or_error;
        match self.deck.cards.get(self.cursor) {
            Some(card) if card.shown => {
                let info = revealed(&card.reward).and_then(|(_, key)| crate::i18n::game(key)).unwrap_or_default();
                let amount = crate::i18n::fmt::grouped(i64::from(card.reward.value));
                (card_name(&card.reward), info.replace("%$d", &amount))
            }
            Some(card) => {
                let (_, label, description) = face(&card.reward);
                (text(label), text(description))
            }
            None => {
                let kept = self.deck.cards.iter().filter(|card| card.revealed).map(|card| card_name(&card.reward));
                (text(CONTINUE_LABEL), kept.collect::<Vec<_>>().join(" / "))
            }
        }
    }

    /// Where there is something new, for the row of cards: a heading, then the places. The package has a picture of each
    /// place and lights those; here the others are left out, so nothing hangs on the light.
    fn news(&self) -> Vec<MenuEntry> {
        let text = crate::i18n::game_or_error;
        let [parts, performance, visual] = SHOP_NAMES.map(text);
        let names = [crate::i18n::t!("markers-new-cars"), parts, performance, visual];
        let entry = |label: String, texture: Option<u32>| MenuEntry {
            value: MenuValue::Part(PartRow::default()),
            icon: texture.map(|texture| MenuIcon { texture, uv: [0.0, 0.0, 1.0, 1.0] }),
            ..MenuEntry::plain(label, true)
        };
        let lit = self.unlocks.into_iter().zip(names).zip(NEW_PICTURES).filter(|((new, _), _)| *new);
        let places: Vec<_> = lit.map(|((_, name), picture)| entry(name, Some(picture))).collect();
        match places.is_empty() {
            true => places,
            false => std::iter::once(entry(text(NEW_ITEMS), None)).chain(places).collect(),
        }
    }

    /// The cards as the Custom look's row of them (`MenuStyle::Cards`).
    pub(super) fn card_page(&self) -> MenuList {
        let card_of = |at: usize| {
            (at == self.cursor && self.stage.open()).then(|| {
                let (name, help) = self.words();
                Box::new(PartCard { name, lines: vec![help], ..PartCard::default() })
            })
        };
        let dealt = self.stage.dealt();
        let faces = self.deck.cards.iter().enumerate().map(|(i, card)| {
            let kind = || crate::i18n::game_or_error(face(&card.reward).1);
            let (label, mark) = match (card.shown, card.revealed) {
                (true, _) => (card_name(&card.reward), PartMark::Done),
                (false, true) => (kind(), PartMark::Turning),
                (false, false) => (kind(), PartMark::None),
            };
            MenuEntry {
                value: MenuValue::Part(PartRow { part: true, mark, card: card_of(i), ..PartRow::default() }),
                icon: Some(MenuIcon { texture: icon(card), uv: [0.0, 0.0, 1.0, 1.0] }),
                ..MenuEntry::plain(label, card.revealed || self.deck.can_pick())
            }
        });
        let entries: Vec<MenuEntry> = faces.filter(|_| dealt).chain(self.news()).collect();
        let nothing = entries.len();
        MenuList {
            title: Text::Game(if dealt { TITLE_LABEL } else { CONGRATULATIONS }).show(),
            message: match self.deck.can_pick() {
                true => self.prompt(),
                false => String::new(),
            },
            entries,
            // No card is selected while they come up.
            selected: match self.stage.open() {
                true => self.cursor,
                false => nothing,
            },
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Cards,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    pub(super) fn slots(&self, cx: &Cx) -> Vec<ObjectRef> {
        (0..self.deck.cards.len() as u32).filter_map(|i| cx.object(BUTTON + i)).collect()
    }

    /// Puts the cards, the texts and the selection as they are now. The package animates them.
    pub(super) fn show_cards(&self, cx: &mut Cx) {
        let remaining = (PICKS.min(self.deck.cards.len()) - self.deck.picks).to_string();
        let text = crate::i18n::game_or_error;
        cx.text_group(COUNT, &text(0x5bb3_a130).replace("%d", &remaining));
        cx.text_group(0xd6c0_e097, &self.prompt());
        let (title, help) = self.words();
        cx.text_object(TITLE, &title);
        cx.text_object(HELP, &help);
        for i in 0..6 {
            let card = self.deck.cards.get(i as usize);
            if let Some(slot) = cx.object(SLOT + i) {
                cx.rt.set_hidden(slot, card.is_none());
            }
            if let (Some(image), Some(card)) = (cx.object(BUTTON + i), card) {
                cx.rt.set_texture(image, icon(card));
            }
        }
        if self.stage == Stage::Choosing {
            self.select(cx);
        }
    }

    /// Makes the card under the cursor the package's button and gives every card the look of its state. The selected card
    /// that has just turned already has it.
    fn select(&self, cx: &mut Cx) {
        if let Some(button) = cx.object(BUTTON + self.cursor as u32)
            && cx.rt.current_button(cx.package) != Some(button)
        {
            cx.rt.focus_button(button);
        }
        for (i, card) in self.deck.cards.iter().enumerate() {
            let Some(image) = cx.object(BUTTON + i as u32) else { continue };
            let script = match (i == self.cursor, card.shown) {
                (true, false) => SCRIPT_HIGHLIGHT,
                (true, true) => TURNED_HIGHLIGHT,
                (false, false) => SCRIPT_UNHIGHLIGHT,
                (false, true) => TURNED_UNHIGHLIGHT,
            };
            let playing = cx.rt.script_of(image);
            let turned_here = i == self.cursor && playing == Some(TURN);
            if playing != Some(script) && !turned_here {
                cx.rt.run_script(image, script);
            }
        }
    }
}
