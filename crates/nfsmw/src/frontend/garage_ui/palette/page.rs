//! A paint page for a look that lays it out itself (`MenuStyle::Palette`): a swatch for every colour, and the card and the
//! money of the garage's other pages (`carousel/page.rs`).

use super::{Cx, Page, Palette, Part, Row, chrome};
use crate::frontend::garage_ui::{
    State, carousel,
    choices::marks::{self, Mark},
    details, finance,
};
use crate::frontend::logic::{ListScreen, Pick};
use crate::garage::{Model, Selection};
use crate::i18n::game;
use crate::ui::theme::custom::menu::swatches::COLUMNS;
use crate::ui::theme::custom::menu::tabs::FIRST_TAB;
use crate::ui::theme::{
    DEFAULT_ASPECT, EntryFlags, MenuEntry, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow, Sheen,
};

/// A colour of the page.
pub(super) struct Swatch {
    pub hash: Option<u32>,
    pub rgb: [u8; 3],
    /// How the paint looks beside others of its colour; none for a colour that is not a paint.
    pub shades: Option<nfsmw_data::car::Shades>,
    pub option: usize,
}

/// The colour of a swatch, and what else its paint shows. A mirror keeps its body colour: its light material leaves it dark
/// for the reflection to fill in.
fn look(swatch: &Swatch) -> ([u8; 3], Option<Sheen>) {
    let Some(shades) = swatch.shades else { return (swatch.rgb, None) };
    let sheen = Sheen { edge: shades.edge, shine: shades.shine, mirror: f32::from(shades.mirror) / 255.0 };
    let colour = match sheen.mirror > 0.5 {
        true => swatch.rgb,
        false => shades.facing,
    };
    (colour, Some(sheen))
}

impl Palette {
    /// Whether the look in use draws this page itself. The gauges' colours are tried on their package's own sample.
    pub(super) fn takes_list(&self, cx: &Cx) -> bool {
        !matches!(self.page, Page::GaugeColors { .. }) && cx.screen_list_look(ListScreen::Garage)
    }

    pub(super) fn colour_page(&self) -> MenuList {
        let state = self.handle.0.lock().unwrap();
        let entry = |(i, swatch): (usize, &Swatch)| {
            let (mark, new) = self.mark(swatch, &state);
            let card = (i == self.picked).then(|| Box::new(self.card(swatch, mark, &state)));
            let (colour, sheen) = look(swatch);
            let row = PartRow { part: true, mark, new, card, colour: Some(colour), sheen, ..PartRow::default() };
            let (value, flags) = (MenuValue::Part(row), EntryFlags::ROW);
            MenuEntry { label: String::new(), enabled: true, value, icon: None, flags }
        };
        MenuList {
            title: self.page.heading_label(&state.model).and_then(game).unwrap_or_else(|| self.page.title()),
            message: String::new(),
            entries: self.colors.iter().enumerate().map(entry).collect(),
            selected: self.picked,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Palette,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    fn mark(&self, swatch: &Swatch, state: &State) -> (PartMark, bool) {
        let badge = match self.color() {
            0 => marks::part(&state.model, Row::Part(Part::Paint), swatch.option),
            1 => marks::part(&state.model, Row::Part(Part::RimPaint), swatch.option),
            _ => None,
        };
        let mark = carousel::part_mark(details::Standing {
            installed: self.wears(swatch, &state.baseline),
            in_cart: self.wears(swatch, &state.cart),
            locked: badge == Some(Mark::Locked),
        });
        (mark, badge == Some(Mark::New))
    }

    /// Whether `selection` has this colour where the page puts it.
    fn wears(&self, swatch: &Swatch, selection: &Selection) -> bool {
        let part = match self.color() {
            0 => Part::Paint,
            1 => Part::RimPaint,
            color => return details::color_matches(Row::Color(color), swatch.rgb, swatch.hash, selection),
        };
        if selection.parts.parts[part as usize] != swatch.hash {
            return false;
        }
        if part == Part::RimPaint {
            return true;
        }
        let finish = self.extra_finish();
        selection.parts.finishes.body == finish && (finish.is_none() || selection.color == Some(swatch.rgb))
    }

    fn card(&self, swatch: &Swatch, mark: PartMark, state: &State) -> PartCard {
        let money = finance::facts(self.page, &state.model, &state.baseline, &state.cart, state.section);
        let (filters, filter) = self.filters(&state.model);
        PartCard {
            name: self.colour_name(swatch, &state.model),
            refusal: chrome::notice(&state.model),
            price: match mark {
                PartMark::Installed => Vec::new(),
                _ => money.price,
            },
            wallet: money.wallet,
            filters,
            filter,
            ..PartCard::default()
        }
    }

    /// The colour as the game's language names it, else the finish it is in.
    fn colour_name(&self, swatch: &Swatch, model: &Model) -> String {
        let named = || {
            let catalog = model.selected()?.parts.as_ref()?;
            let part = match self.color() {
                0 => Part::Paint,
                1 => Part::RimPaint,
                _ => return None,
            };
            let hash = swatch.hash.or(catalog.stock[part as usize])?;
            game(catalog.paint_names.get(&hash)?.1)
        };
        named().filter(|name| !name.is_empty()).unwrap_or_else(|| self.finish_label(self.family, model))
    }

    /// The finishes of the car's paint, or the colours of a vinyl, and which one is open.
    fn filters(&self, model: &Model) -> (Vec<String>, usize) {
        let layers: &[u32] = match (self.page, self.channels) {
            (Page::Paint { color: 0, .. }, _) => {
                return ((0..self.families.len()).map(|i| self.finish_label(i, model)).collect(), self.family);
            }
            (Page::Paint { color: 2..=4, .. }, 2) => &[0x5198_ba16, 0x5198_be57],
            (Page::Paint { color: 2..=4, .. }, 3) => &[0x5198_ba17, 0x5198_be58, 0x5198_c299],
            _ => return (Vec::new(), 0),
        };
        (layers.iter().map(|label| game(*label).unwrap_or_default()).collect(), self.channel)
    }

    /// One step over the grid: a colour along, or a row down for the steps the original takes over its own rows.
    pub(super) fn step_listed(&mut self, cx: &mut Cx, by: isize) {
        let last = self.colors.len() - 1;
        let next = match by {
            -1 | 1 => self.picked.saturating_add_signed(by),
            down if down > 0 && self.picked / COLUMNS < last / COLUMNS => self.picked + COLUMNS,
            up if up < 0 && self.picked >= COLUMNS => self.picked - COLUMNS,
            _ => return,
        };
        let next = next.min(last);
        if next != self.picked {
            self.choose(cx, next);
        }
    }

    /// The pointer on a colour or on a filter. Passing over a colour does not paint the car.
    pub(super) fn pick(&mut self, cx: &mut Cx, at: usize, pick: Pick) {
        if self.done || pick == Pick::Hover {
            return;
        }
        if let Some(filter) = at.checked_sub(FIRST_TAB) {
            let open = match self.page {
                Page::Paint { color: 0, .. } => self.family,
                _ => self.channel,
            };
            match filter as isize - open as isize {
                0 => {}
                by => self.change_finish(cx, by),
            }
            return;
        }
        match at == self.picked {
            true => self.add(cx),
            false => self.choose(cx, at),
        }
    }
}
