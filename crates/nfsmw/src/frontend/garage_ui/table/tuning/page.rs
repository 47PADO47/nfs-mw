//! Performance Tuning for a look that lays it out itself: a settings page with a balance for every slider, the open
//! profile over them, and what the selected slider does beside them, so the page needs no help panel.

use super::{Tuning, help};
use crate::frontend::logic::{Cx, Pick};
use crate::garage::menu_rows::Row;
use crate::i18n::t;
use crate::ui::theme::custom::menu::balance_at;
use crate::ui::theme::{DEFAULT_ASPECT, MenuEntry, MenuList, MenuStyle, MenuValue};
use nfsmw_data::car::physics::tuning::TuningCategory;

/// The option of a slider in its middle, where the car is as it was built.
const MIDDLE: i8 = 5;

impl Tuning {
    pub(super) fn tuning_page(&self) -> MenuList {
        let model = self.handle.model();
        let text = |label: u32| crate::i18n::game(label).unwrap_or_default();
        let profile = text(0x4023_0063 + u32::from(model.draft.tuning.active.min(2)));
        let slider = |(i, category): (usize, TuningCategory)| {
            let row = Row::Tuning(category);
            let level = row.options(&model).1.min(10) as i8 - MIDDLE;
            let label = Some(text(help::words(&model, i).0)).filter(|name| !name.is_empty());
            let label = label.unwrap_or_else(|| category.label().into());
            MenuEntry { value: MenuValue::Balance(level), ..MenuEntry::plain(label, row.enabled(&model)) }
        };
        let sliders = TuningCategory::ALL.into_iter().enumerate().map(slider);
        MenuList {
            title: t!("garage-tuning"),
            message: text(help::words(&model, self.picked).1),
            entries: std::iter::once(MenuEntry::title(profile)).chain(sliders).collect(),
            selected: self.picked + 1,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Sub,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }

    /// The pointer on a row: passing over it selects it, a press on its balance sets it.
    pub(super) fn pick_slider(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        let Some(at) = row.checked_sub(1).filter(|at| *at < TuningCategory::ALL.len() && !self.done) else { return };
        self.picked = at;
        let slider = Row::Tuning(TuningCategory::ALL[at]);
        if let Pick::Press(_, along) = pick
            && slider.enabled(&self.handle.model())
            && let Some(level) = balance_at(along)
        {
            self.handle.preview(slider, (level + MIDDLE) as usize);
        }
        self.refresh(cx);
    }
}
