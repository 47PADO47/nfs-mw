//! My Cars and Add Car for a look that lays them out itself: My Cars as a page of the garage (`MenuStyle::Shop`), Add Car as
//! a car select (`frontend/car_card.rs`).

use super::{Cx, Manager, Pick, inspection_title};
use crate::frontend::car_card::page;
use crate::garage::Category;
use crate::i18n::t;
use crate::ui::theme::remastered::menu::layout::window_start;
use crate::ui::theme::{
    CarCard, DEFAULT_ASPECT, EntryFlags, MenuEntry, MenuList, MenuStyle, MenuValue, PartCard, PartRow,
};

impl Manager {
    /// The cars the player keeps, and the way to add one, with the bars of the selected car.
    pub(super) fn garage_page(&self) -> MenuList {
        let model = self.handle.model();
        let mut entries: Vec<_> = model
            .custom_slots
            .iter()
            .map(|(id, label)| self.row(inspection_title(&model, id, label.clone())))
            .collect();
        if self.add_tile() {
            entries.push(self.row(t!("car-select-add")));
        }
        let card = model.custom_slots.get(self.picked).and(model.selected()).map(|car| {
            let (name, maker) = crate::car_names::display(&car.folder, &car.manufacturer, &[], &crate::i18n::game);
            PartCard {
                name,
                lines: vec![maker].into_iter().filter(|maker| !maker.is_empty()).collect(),
                ratings: car.performance_ratings.map(|ratings| ratings.rating(model.draft.performance)),
                ..PartCard::default()
            }
        });
        if let Some(MenuEntry { value: MenuValue::Part(row), .. }) = entries.get_mut(self.picked) {
            row.card = card.map(Box::new);
        }
        MenuList {
            title: crate::i18n::game(0x3179_44de).unwrap_or_else(|| self.page.title()),
            message: String::new(),
            // The selection stays in the middle of a garage longer than the screen.
            first: window_start((self.picked + 1).saturating_sub(4), self.picked, entries.len()),
            entries,
            selected: self.picked,
            hints: Vec::new(),
            style: MenuStyle::Shop,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    fn row(&self, label: String) -> MenuEntry {
        let value = MenuValue::Part(PartRow::default());
        MenuEntry { label, enabled: true, value, icon: None, flags: EntryFlags::ROW }
    }

    /// The pointer on a car. Passing over one leaves it: the car in the room would change under the pointer.
    pub(super) fn pick_car(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        match pick {
            Pick::Press(..) if self.done => {}
            Pick::Press(..) if row == self.picked => self.accept(),
            Pick::Press(..) => self.choose(cx, row),
            Pick::Hover => {}
        }
    }

    /// The page of the car that could be added, as it leaves the factory.
    pub(super) fn car_page(&self) -> MenuList {
        let model = self.handle.model();
        let title = t!("car-select-add");
        let cars: Vec<_> = model.cars.iter().filter(|car| car.category == Category::Racing).collect();
        let Some(car) = cars.get(self.picked) else { return page(title, String::new(), CarCard::default()) };
        let (name, maker) = crate::car_names::display(&car.folder, &car.manufacturer, &[], &crate::i18n::game);
        let card = CarCard {
            maker,
            place: self.picked + 1,
            count: cars.len(),
            ratings: car.performance_ratings.map(|ratings| ratings.rating(Default::default())),
            locked: car.unavailable.clone(),
            ..CarCard::default()
        };
        page(title, name, card)
    }
}
