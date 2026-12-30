//! The garage's pages for a look that lays them out itself (`MenuStyle::Shop`, `ListScreen::Garage`): the entries of the
//! icon strip as rows, each with how it stands with the car, and what is known of the selected one.

use nfsmw_data::car::finishes::Finish;

use super::choices::marks::{self, Mark};
use super::{Carousel, choices, names};
use crate::frontend::garage_ui::{Page, Section, State, chrome, details, finance};
use crate::frontend::logic::{Cx, ListScreen, Pick};
use crate::garage::menu_rows::Row;
use crate::garage::{Model, Selection};
use crate::i18n::t;
use crate::ui::Text;
use crate::ui::theme::custom::menu::tabs::FIRST_TAB;
use crate::ui::theme::remastered::menu::layout::window_start;
use crate::ui::theme::{
    DEFAULT_ASPECT, EntryFlags, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue, PartCard, PartMark, PartRow,
};

/// What a page was made from. The page is made again when any of it changes.
#[derive(Clone, PartialEq)]
pub(super) struct Seen {
    page: Page,
    picked: usize,
    draft: Selection,
    baseline: Selection,
    cart: Selection,
    cash: Option<u32>,
    backroom: bool,
    locked: bool,
    notice: Option<String>,
    unlocks: Option<nfsmw_career::economy::unlocks::View>,
}

/// The families of spoilers, by group, and the colours of decals (black, then white).
const SPOILERS: [u32; 4] = [0x01f0_e2b2, 0x0205_b328, 0x0991_2746, 0x0e74_16fc];
const DECALS: [u32; 2] = [0x41f0_a3a5, 0x436a_98e9];

impl Carousel {
    /// Only the gauge preview needs its package's sample.
    pub(super) fn takes_list(&self, cx: &Cx) -> bool {
        let kept = matches!(self.page, Page::Choices { row: Row::Gauge, .. });
        !kept && cx.screen_list_look(ListScreen::Garage)
    }

    /// Brings the page up to date, or lets it go when the look in use does not draw it.
    pub(super) fn refresh_list(&mut self, cx: &Cx) {
        if !self.takes_list(cx) {
            self.shown = None;
            return;
        }
        let state = self.handle.0.lock().unwrap();
        let seen = Seen {
            page: self.page,
            picked: self.picked,
            draft: state.model.draft.clone(),
            baseline: state.baseline.clone(),
            cart: state.cart.clone(),
            cash: state.model.shop_cash,
            backroom: state.model.backroom,
            locked: state.model.selection_locked,
            notice: chrome::notice(&state.model),
            unlocks: state.model.unlocks.clone(),
        };
        if self.shown.as_ref().is_some_and(|(last, _)| *last == seen) {
            return;
        }
        // The rows stay where they are while the selection moves among them.
        let first = self.shown.as_ref().filter(|(last, _)| last.page == seen.page).map_or(0, |(_, list)| list.first);
        let list = self.list_of(&state, first);
        drop(state);
        self.shown = Some((seen, list));
    }

    fn list_of(&self, state: &State, first: usize) -> MenuList {
        let model = &state.model;
        if self.page == Page::Showcase {
            let names = model
                .selected()
                .map(|car| crate::car_names::display(&car.folder, &car.manufacturer, &[], &crate::i18n::game));
            return crate::frontend::car_card::showcase(names.unwrap_or_default());
        }
        let mut standing = Standings::new(state);
        let mut entries: Vec<_> = self.entries.iter().map(|item| self.entry(item, model, &mut standing)).collect();
        // Numbers and the finish of a paint are only told apart on the car that wears them: the selected choice is compared
        // the way Accept compares it.
        if let Some(entry) = entries.get_mut(self.picked)
            && let MenuValue::Part(row) = &mut entry.value
            && row.part
        {
            row.mark = part_mark(self.standing_in(state));
        }
        if let Some(entry) = entries.get_mut(self.picked)
            && let MenuValue::Part(row) = &mut entry.value
        {
            row.card = Some(Box::new(self.card(state, &entry.label, row.mark)));
        }
        MenuList {
            title: title(self.page, model),
            message: String::new(),
            first: window_start(first, self.picked, entries.len()),
            entries,
            selected: self.picked,
            hints: Vec::new(),
            style: MenuStyle::Shop,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    fn entry(&self, item: &choices::Item, model: &Model, standing: &mut Standings) -> MenuEntry {
        let label = details::package(model, item.row, item.option)
            .and_then(|package| Text::Game(package.name).resolve())
            .or_else(|| names::label(self.page, item, model))
            .unwrap_or_else(|| item.label.clone());
        let row = match item.row.zip(item.option) {
            Some((row, option)) => {
                let (installed, cart) = standing.of(row);
                let badge = marks::part(model, row, option);
                let mark = part_mark(details::Standing {
                    installed: option == installed,
                    in_cart: option == cart,
                    locked: badge == Some(Mark::Locked),
                });
                PartRow { part: true, mark, new: badge == Some(Mark::New), ..PartRow::default() }
            }
            None => self.category_row(item, standing.state),
        };
        // The parts of a page all have the picture of the page; only the pages tell each other apart by theirs.
        let swatch = (crate::ui::strip_icon::SWATCH..crate::ui::strip_icon::SWATCH + 32).contains(&item.texture);
        let icon = (!row.part || swatch).then_some(MenuIcon { texture: item.texture, uv: [0.0, 0.0, 1.0, 1.0] });
        MenuEntry { label, enabled: item.enabled, value: MenuValue::Part(row), icon, flags: EntryFlags::ROW }
    }

    /// How an entry that opens another page stands: what the original marks beside it, for every entry instead of the
    /// selected one only.
    fn category_row(&self, item: &choices::Item, state: &State) -> PartRow {
        let known = marks::mark(item, &state.model);
        let (installed, in_cart) =
            marks::fitted(self.page, item, &state.model, &state.baseline.parts, &state.cart.parts);
        let locked = known == Some(Mark::Locked);
        PartRow {
            mark: part_mark(details::Standing { installed, in_cart, locked }),
            // A page this car has no parts for has nothing new either.
            new: known == Some(Mark::New) && item.enabled,
            ..PartRow::default()
        }
    }

    /// What is said while the picked entry, named `name`, is selected.
    fn card(&self, state: &State, name: &str, mark: PartMark) -> PartCard {
        let model = &state.model;
        let money = finance::facts(self.page, model, &state.baseline, &state.cart, state.section);
        let (filters, filter) = self.filters(model);
        let item = self.entries.get(self.picked);
        let part = item.filter(|item| item.row.is_some());
        let refusal = item.and_then(|item| item.blocked.clone()).or_else(|| chrome::notice(model));
        let performance = matches!(
            self.page,
            Page::Main
                | Page::Categories { section: Section::Performance, .. }
                | Page::Choices { row: Row::Performance(_) | Row::Junkman(_), .. }
        );
        let ratings = performance.then(|| details::ratings(model, &state.baseline)).flatten();
        let name = match (part, ratings.is_some() || refusal.is_some()) {
            (Some(_), _) => name.to_owned(),
            (None, true) => car_name(model),
            (None, false) => String::new(),
        };
        let price = match mark {
            PartMark::Installed => Vec::new(),
            _ => money.price,
        };
        PartCard {
            name,
            lines: part.map_or_else(|| unseen(item, model), |item| details::lines(model, item.row, item.option)),
            refusal,
            ratings: ratings.map(|(with, _)| with),
            installed: ratings.map(|(_, as_it_is)| as_it_is),
            price: price.into_iter().filter(|_| part.is_some()).collect(),
            wallet: money.wallet,
            filters,
            filter,
            ..PartCard::default()
        }
    }

    /// What left and right step through on this page, and which one is open (`filters.rs`).
    fn filters(&self, model: &Model) -> (Vec<String>, usize) {
        let named = |labels: &[u32]| labels.iter().map(|label| crate::i18n::game(*label).unwrap_or_default()).collect();
        match self.page {
            Page::Spoilers { group, .. } => (named(&SPOILERS), usize::from(group)),
            Page::Rims { brand, radius, .. } if brand != 0 => {
                let radii = choices::radii(model, brand);
                let open = radii.iter().position(|size| *size == radius).unwrap_or(0);
                (radii.into_iter().map(|size| format!("{size}\"")).collect(), open)
            }
            Page::Choices { row: Row::Decal(_, _), .. } => (named(&DECALS), usize::from(!self.decal_black)),
            Page::Vinyls { .. } if crate::modding::finish_lab() => {
                let finish = model.draft.parts.finishes.vinyl;
                let names =
                    Finish::CHOICES.iter().map(|choice| choice.map_or("Auto", Finish::label).to_owned()).collect();
                (names, Finish::CHOICES.iter().position(|choice| *choice == finish).unwrap_or(0))
            }
            _ => (Vec::new(), 0),
        }
    }

    /// The pointer on the row `row` of the page, or on a filter. Passing over a part does not fit it: the car would change
    /// under a pointer on its way to somewhere else.
    pub(super) fn pick(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        if self.leaving {
            return;
        }
        if let Some(filter) = row.checked_sub(FIRST_TAB) {
            self.pick_filter(cx, filter, pick);
            return;
        }
        let part = self.entries.get(row).is_some_and(|item| item.row.is_some());
        match (pick, row == self.picked) {
            (Pick::Hover, false) if !part => self.choose(cx, row),
            (Pick::Hover, _) => {}
            (Pick::Press(..), true) => self.accept(cx),
            (Pick::Press(..), false) => self.choose(cx, row),
        }
    }

    fn pick_filter(&mut self, cx: &mut Cx, filter: usize, pick: Pick) {
        if pick == Pick::Hover {
            return;
        }
        let (filters, open) = self.filters(&self.handle.model());
        let by = filter as isize - open as isize;
        if by != 0 && filter < filters.len() {
            self.step_filter(cx, by);
        }
    }
}

/// Which choice of a row the car has and which one the cart holds, looked up once for the rows of a page.
struct Standings<'a> {
    state: &'a State,
    known: Vec<(Row, usize, usize)>,
}

impl<'a> Standings<'a> {
    fn new(state: &'a State) -> Self {
        Self { state, known: Vec::new() }
    }

    fn of(&mut self, row: Row) -> (usize, usize) {
        if let Some((_, installed, cart)) = self.known.iter().find(|(known, ..)| *known == row) {
            return (*installed, *cart);
        }
        let mut model = self.state.model.clone();
        let mut chosen = |selection: &Selection| {
            model.draft = selection.clone();
            row.options(&model).1
        };
        let (installed, cart) = (chosen(&self.state.baseline), chosen(&self.state.cart));
        self.known.push((row, installed, cart));
        (installed, cart)
    }
}

/// What there is to say of the gauges while the HUD in use draws its own: where a set that is bought now shows.
fn unseen(item: Option<&choices::Item>, model: &Model) -> Vec<String> {
    let gauges = item.is_some_and(|item| matches!(item.next, Some(Page::Choices { row: Row::Gauge, .. })));
    match gauges && model.gauges_hidden {
        true => vec![t!("garage-gauges-elsewhere")],
        false => Vec::new(),
    }
}

/// The one mark a row has room for: what is on the car says more than that the shop would not sell it now.
pub(in crate::frontend::garage_ui) fn part_mark(standing: details::Standing) -> PartMark {
    match standing {
        details::Standing { installed: true, .. } => PartMark::Installed,
        details::Standing { in_cart: true, .. } => PartMark::InCart,
        details::Standing { locked: true, .. } => PartMark::Locked,
        _ => PartMark::None,
    }
}

/// The title of `page` as the language names it.
fn title(page: Page, model: &Model) -> String {
    // The game's own text for its first page is a name for itself, "Customize Main".
    if page == Page::Main && !model.backroom {
        return t!("garage-customize");
    }
    page.component_title(model)
        .or_else(|| page.heading_label(model).and_then(crate::i18n::game))
        .unwrap_or_else(|| page.title())
}

fn car_name(model: &Model) -> String {
    let Some(car) = model.selected() else { return String::new() };
    crate::car_names::display(&car.folder, &car.manufacturer, &[], &crate::i18n::game).0
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
