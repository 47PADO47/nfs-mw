//! What Accept does on the focused entry of a carousel.

use super::super::{Page, Request};
use super::Carousel;
use crate::frontend::{
    confirm::Alert,
    ids,
    logic::{Command, Cx},
};
use crate::ui::Text;
use nfsmw_data::car::customization::Category as Part;

/// "You must install aftermarket rims before you can paint them.": Rim Paint with the stock rims in the cart.
const STOCK_RIMS: u32 = 0xbdb1_9a9f;

impl Carousel {
    pub(super) fn accept(&mut self, cx: &mut Cx) {
        if self.handle.model().preview_loading {
            cx.rt.post_to_package(cx.package, ids::INPUT_ENABLE);
            return;
        }
        if self.leaving {
            return;
        }
        if self.row().is_some() && self.handle.model().selection_locked {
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
                cx.send(Command::Alert(Alert::untitled(Text::Game(STOCK_RIMS)).answered_ok()));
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

    /// Puts the previewed choice in the cart. The list stays open with the cart marker on the choice; Back leaves it.
    fn add(&mut self, cx: &mut Cx) {
        self.handle.add_to_cart();
        self.refresh(cx);
        cx.rt.post_to_package(cx.package, ids::INPUT_ENABLE);
    }
}
