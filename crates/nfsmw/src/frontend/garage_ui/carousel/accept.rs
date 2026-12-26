//! What Accept does on the focused entry of a carousel.

use super::super::backroom::{self, Door};
use super::super::details::{self, Standing};
use super::super::{Page, Request, State};
use super::Carousel;
use crate::frontend::{
    confirm::{Alert, Look},
    ids,
    logic::{Command, Cx},
};
use crate::ui::Text;
use nfsmw_data::car::customization::Category as Part;

/// "You must install aftermarket rims before you can paint them.": Rim Paint with the stock rims in the cart.
const STOCK_RIMS: u32 = 0xbdb1_9a9f;

impl Carousel {
    /// The button for the backroom. The pad reports it twice, as a message and as a button, so a warning that is up stays the only one.
    pub(super) fn knock(&mut self, cx: &mut Cx) {
        if self.door_opens.is_some() {
            return;
        }
        match backroom::door(&self.handle.model()) {
            Door::Closed => {}
            Door::Open => self.enter_backroom(cx),
            Door::Warns { then_opens } => {
                self.door_opens = Some(then_opens);
                cx.send(Command::Alert(
                    Alert::looking(Look::Info, Text::Game(backroom::UNUSABLE_MARKERS)).answered_ok(),
                ));
            }
        }
    }

    pub(super) fn enter_backroom(&mut self, cx: &mut Cx) {
        self.handle.request(Request::Backroom(true));
        self.leave(cx, Request::Replace(Page::Main));
    }

    pub(super) fn accept(&mut self, cx: &mut Cx) {
        if self.leaving {
            return;
        }
        // Only a choice for the car has to wait for the car that wears it: the way to another page does not.
        let goes_on = self.entries.get(self.picked).is_some_and(|item| item.next.is_some());
        if !goes_on && self.handle.model().preview_loading {
            self.wanted = Some(self.picked);
            cx.rt.post_to_package(cx.package, ids::INPUT_ENABLE);
            return;
        }
        if self.row().is_some() && self.handle.model().selection_locked {
            details::refuse(cx, Standing { locked: true, ..Default::default() });
            cx.rt.post_to_package(cx.package, ids::INPUT_ENABLE);
            return;
        }
        let Some(item) = self.entries.get(self.picked).filter(|item| item.enabled) else {
            cx.rt.post_to_package(cx.package, ids::INPUT_ENABLE);
            return;
        };
        if let Some(page) = item.next {
            if matches!(page, Page::Paint { color: 1, .. })
                && !crate::garage::menu_rows::Row::Color(1).enabled(&self.handle.model())
            {
                cx.send(Command::Alert(Alert::looking(Look::Attention, Text::Game(STOCK_RIMS)).answered_ok()));
                cx.rt.post_to_package(cx.package, ids::INPUT_ENABLE);
                return;
            }
            self.leave(cx, Request::Push(page));
            return;
        }
        let stock = match self.page {
            Page::VinylGroups { .. } => Some(Part::Vinyl),
            Page::RimBrands { .. } => Some(Part::Wheels),
            _ => None,
        };
        if let Some(part) = stock.filter(|_| item.option == Some(0)) {
            self.handle.preview(crate::garage::menu_rows::Row::Part(part), 0);
            self.add(cx);
            return;
        }
        if self.row() == Some(crate::garage::menu_rows::Row::Part(Part::Vinyl)) {
            let model = self.handle.model();
            let recolors = model
                .selected()
                .and_then(|car| car.parts.as_ref())
                .and_then(|catalog| catalog.vinyl_remaps.get(&model.draft.parts.parts[Part::Vinyl as usize]?))
                .copied()
                .unwrap_or(0);
            if recolors > 0 {
                self.leave(cx, Request::Push(Page::Paint { color: 2, backroom: self.page.backroom() }));
                return;
            }
        }
        if self.row() == Some(crate::garage::menu_rows::Row::Gauge) {
            self.leave(cx, Request::Push(Page::GaugeColors { backroom: self.page.backroom() }));
            return;
        }
        self.add(cx);
    }

    /// Carries out an Accept that waited for the car, once the car wears the choice it was pressed on.
    pub(super) fn accept_wanted(&mut self, cx: &mut Cx) {
        if self.wanted.is_none() || self.handle.model().preview_loading {
            return;
        }
        if self.wanted.take() == Some(self.picked) {
            self.accept(cx);
        }
    }

    fn standing(&self) -> Standing {
        self.standing_in(&self.handle.0.lock().unwrap())
    }

    /// How the focused choice stands with the car and the cart.
    pub(super) fn standing_in(&self, state: &State) -> Standing {
        let Some(row) = self.row() else { return Standing::default() };
        let option = self.entries.get(self.picked).and_then(|item| item.option).unwrap_or(0);
        details::standing(&state.model, row, option, &state.baseline, &state.cart)
    }

    /// Puts the previewed choice in the cart. The list stays open with the cart marker on the choice; Back leaves it.
    /// A choice that is in the cart or on the car already is refused; the one on the car takes its replacement out of the cart.
    fn add(&mut self, cx: &mut Cx) {
        let standing = self.standing();
        if !standing.in_cart {
            self.handle.add_to_cart();
        }
        self.refresh(cx);
        details::refuse(cx, standing);
        cx.rt.post_to_package(cx.package, ids::INPUT_ENABLE);
    }
}
