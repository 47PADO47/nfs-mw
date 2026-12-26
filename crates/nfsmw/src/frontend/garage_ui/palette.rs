//! The original Paint.fng eighty-swatch grid, populated with installed colours.

use super::{GarageUi, Page, Request, chrome};
use crate::frontend::icon_strip::{Face, IconStrip, WHITE};
use crate::frontend::logic::{Cx, Footer, Pick, ScreenLogic};
use crate::garage::{Selection, menu_rows::Row};
use crate::ui::{UiAssets, theme::MenuList};
use blackbox_feng::{ObjectRef, ids::*};
use glam::Vec2;
use nfsmw_data::car::customization::Category as Part;

mod finish;
mod highlight;
use finish::page_for;

mod page;
use page::Swatch;
mod pointer;

pub(super) struct Palette {
    handle: GarageUi,
    page: Page,
    entry: Selection,
    families: Vec<String>,
    family: usize,
    family_cursors: Vec<usize>,
    colors: Vec<Swatch>,
    picked: usize,
    objects: Vec<ObjectRef>,
    done: bool,
    channel: usize,
    channels: usize,
    cursors: [usize; 3],
    layers: Option<IconStrip>,
    /// Whether the look in use draws the page itself (`page.rs`).
    listed: bool,
}

impl Palette {
    pub fn new(handle: GarageUi, page: Page) -> Self {
        let model = handle.model();
        let mut families: Vec<String> = Vec::new();
        if let Some(catalog) = model.selected().and_then(|car| car.parts.as_ref()) {
            for (_, hash) in &catalog.finishes {
                if let Some(family) = page_for(catalog, *hash).map(str::to_owned)
                    && !families.contains(&family)
                {
                    families.push(family);
                }
            }
            for choice in &catalog.choices[Part::Paint as usize] {
                if let Some(family) = page_for(catalog, choice.hash).map(str::to_owned)
                    && !families.contains(&family)
                {
                    families.push(family);
                }
            }
        }
        if crate::modding::finish_lab()
            && let Some(catalog) = model.selected().and_then(|c| c.parts.as_ref())
        {
            finish::expand(catalog, &mut families);
        }
        if families.is_empty() {
            families.push(String::new());
        }
        let family = model
            .selected()
            .and_then(|car| car.parts.as_ref())
            .and_then(|catalog| {
                if let Some(finish) = model.draft.parts.finishes.body
                    && let Some(i) = families.iter().position(|name| name == finish.label())
                {
                    return Some(i);
                }
                let hash = model.draft.parts.parts[Part::Paint as usize].or(catalog.stock[Part::Paint as usize])?;
                let family = page_for(catalog, hash)?;
                families.iter().position(|candidate| candidate == family)
            })
            .unwrap_or(0);
        let mut channels = model
            .selected()
            .and_then(|car| car.parts.as_ref())
            .and_then(|catalog| catalog.vinyl_remaps.get(&model.draft.parts.parts[Part::Vinyl as usize]?))
            .copied()
            .unwrap_or(1)
            .clamp(1, 3);
        if matches!(page, Page::GaugeColors { .. }) {
            channels = 3;
        }
        let family_cursors = vec![0; families.len()];
        Self {
            entry: model.draft,
            handle,
            page,
            families,
            family,
            family_cursors,
            colors: Vec::new(),
            picked: 0,
            objects: Vec::new(),
            done: false,
            channel: 0,
            channels,
            cursors: [0; 3],
            layers: None,
            listed: false,
        }
    }

    fn color(&self) -> usize {
        match self.page {
            Page::GaugeColors { .. } => [6, 7, 5][self.channel],
            Page::Paint { color: 2..=4, .. } => 2 + self.channel,
            Page::Paint { color, .. } => color,
            _ => 0,
        }
    }

    fn rebuild(&mut self, cx: &mut Cx) {
        let model = self.handle.model();
        self.colors.clear();
        let Some(car) = model.selected() else { return };
        let Some(catalog) = &car.parts else { return };
        if self.color() >= 2 {
            self.colors.extend(catalog.color_palettes[self.color() - 2].iter().map(|color| Swatch {
                hash: Some(color.hash),
                rgb: color.rgb,
                shades: None,
                option: 0,
            }));
            let rgb = Row::Color(self.color()).color(&model);
            let selected = match self.color() {
                color @ 2..=4 => model.draft.parts.vinyl_color_parts[color - 2],
                color @ 5..=7 => model.draft.gauges.color_parts[color - 5],
                _ => None,
            };
            self.picked = self
                .colors
                .iter()
                .position(|swatch| selected.map_or(rgb == Some(swatch.rgb), |hash| swatch.hash == Some(hash)))
                .unwrap_or(0);
            self.refresh(cx);
            return;
        }
        let category = match self.color() {
            1 => Part::RimPaint,
            _ => Part::Paint,
        };
        let family = self.extra_finish().map_or(self.families[self.family].as_str(), |_| "GLOSS");
        let shades = |hash: &u32| catalog.paint_shades.get(hash).copied();
        if let Some(hash) = catalog.stock[category as usize]
            && (self.color() == 1 || page_for(catalog, hash) == Some(family))
            && let Some(rgb) = catalog.colors.get(&hash).copied()
        {
            self.colors.push(Swatch { hash: None, rgb, shades: shades(&hash), option: 0 });
        }
        for (index, choice) in catalog.choices[category as usize].iter().enumerate() {
            if self.color() == 0 && page_for(catalog, choice.hash) != Some(family) {
                continue;
            }
            let Some(rgb) = catalog.colors.get(&choice.hash).copied() else {
                continue;
            };
            self.colors.push(Swatch { hash: Some(choice.hash), rgb, shades: shades(&choice.hash), option: index + 1 });
        }
        self.sort_swatches(catalog, category);
        if self.apply_finish(catalog, model.draft.color) {
            self.refresh(cx);
            return;
        }
        let selected = match self.color() {
            0 => model.draft.parts.parts[Part::Paint as usize],
            1 => model.draft.parts.parts[Part::RimPaint as usize],
            _ => None,
        };
        let rgb = Row::Color(self.color()).color(&model);
        self.picked = self
            .colors
            .iter()
            .position(|swatch| swatch.hash == selected)
            .or_else(|| self.colors.iter().position(|swatch| rgb == Some(swatch.rgb)))
            .unwrap_or(0);
        self.refresh(cx);
    }

    fn refresh(&self, cx: &mut Cx) {
        self.handle.header(cx, self.page);
        if self.color() == 1 || (matches!(self.page, Page::Paint { color: 2..=4, .. }) && self.channels == 1) {
            for hash in [0x2c52_6172, 0x2c3c_c2d3, 0x5363_9a10] {
                cx.hide(hash, true);
            }
        }
        if self.color() == 1 {
            cx.hide(0x7800_8599, false);
        }
        let count = self.objects.len().max(1);
        let base = self.picked / count * count;
        for (index, object) in self.objects.iter().copied().enumerate() {
            let swatch = self.colors.get(base + index);
            cx.rt.set_hidden(object, swatch.is_none());
            if let Some(swatch) = swatch {
                cx.rt.set_colour_rgba(object, [swatch.rgb[0], swatch.rgb[1], swatch.rgb[2], 255]);
                chrome::native_focus(cx, object, base + index == self.picked);
            }
        }
        let family = self.family_label();
        chrome::text(cx, "FINISH_NAME", &family);
        cx.text_object(0x7800_8599, &family);
        if matches!(self.page, Page::Paint { color: 2..=4, .. }) {
            let key = match (self.channels, self.channel) {
                (1, _) => 0xd8ee_1a80,
                (2, 0) => 0x5198_ba16,
                (2, _) => 0x5198_be57,
                (3, 0) => 0x5198_ba17,
                (3, 1) => 0x5198_be58,
                _ => 0x5198_c299,
            };
            if let Some(object) = cx.object(0x7800_8599) {
                cx.rt.set_label(object, key);
            }
        }
        chrome::selection(cx, &family, self.picked + 1, self.colors.len());
        if let Some(layers) = &self.layers {
            layers.place(cx);
            chrome::selection(
                cx,
                ["Needle Color", "Lettering Color", "Backing Color"][self.channel],
                self.picked + 1,
                self.colors.len(),
            );
            super::gauge_preview::refresh(cx, &self.handle.model());
        }
        if let Some(swatch) = self.colors.get(self.picked) {
            let state = self.handle.0.lock().unwrap();
            let row = match self.color() {
                0 => Row::Part(Part::Paint),
                1 => Row::Part(Part::RimPaint),
                color => Row::Color(color),
            };
            match self.color() {
                0 | 1 => super::details::refresh(cx, &state.model, row, swatch.option, &state.baseline, &state.cart),
                _ => super::details::color_status(
                    cx,
                    row,
                    swatch.rgb,
                    swatch.hash,
                    &state.model,
                    &state.baseline,
                    &state.cart,
                ),
            }
        }
        if let Some(object) = self.objects.get(self.picked % count).copied()
            && cx.rt.current_button(cx.package) != Some(object)
        {
            cx.rt.focus_button(object);
        }
        if matches!(self.page, Page::GaugeColors { .. }) {
            highlight::follow(cx, &self.objects, self.picked % count);
        }
    }

    fn choose(&mut self, cx: &mut Cx, at: usize) {
        let Some(swatch) = self.colors.get(at) else {
            return;
        };
        self.picked = at;
        let color = self.color();
        let mut state = self.handle.0.lock().unwrap();
        if color <= 1 {
            let part = match color {
                0 => Part::Paint,
                _ => Part::RimPaint,
            };
            Row::Part(part).set(&mut state.model, swatch.option);
            let finish = self.extra_finish();
            Row::Color(color).set_color(&mut state.model, finish.map(|_| swatch.rgb));
            if color == 0 {
                state.model.draft.parts.finishes.body = finish;
            }
        }
        if color > 1 {
            Row::Color(color).set_color(&mut state.model, Some(swatch.rgb));
            match color {
                2..=4 => state.model.draft.parts.vinyl_color_parts[color - 2] = swatch.hash,
                5..=7 => state.model.draft.gauges.color_parts[color - 5] = swatch.hash,
                _ => {}
            }
        }
        let selection = state.model.draft.clone();
        state.requests.push(Request::event(crate::garage::MenuEvent::Preview(selection)));
        drop(state);
        self.refresh(cx);
    }

    fn shift(&mut self, cx: &mut Cx, by: isize) {
        if self.colors.is_empty() {
            return;
        }
        if self.listed {
            self.step_listed(cx, by);
            return;
        }
        if matches!(self.page, Page::GaugeColors { .. }) {
            self.choose(cx, (self.picked as isize + by).rem_euclid(self.colors.len() as isize) as usize);
            return;
        }
        if by.unsigned_abs() == 1 {
            let first = self.picked / 20 * 20;
            let count = (self.colors.len() - first).min(20);
            self.choose(cx, first + (self.picked as isize - first as isize + by).rem_euclid(count as isize) as usize);
            return;
        }
        if by == 20 && self.picked / 20 < (self.colors.len() - 1) / 20 {
            self.choose(cx, (self.picked + 20).min(self.colors.len() - 1));
            return;
        }
        let Some(next) = self.picked.checked_add_signed(by).filter(|next| *next < self.colors.len()) else {
            return;
        };
        self.choose(cx, next);
    }

    /// Puts the shown colour in the cart. The palette stays open with the cart marker; Back leaves it.
    fn add(&mut self, cx: &mut Cx) {
        if !self.handle.model().selection_locked {
            self.handle.add_to_cart();
            self.entry = self.handle.model().draft.clone();
        }
        self.refresh(cx);
        cx.rt.post_to_package(cx.package, crate::frontend::ids::INPUT_ENABLE);
    }

    /// Leaves with what the cart got here, or with what the page opened with.
    fn close(&mut self) {
        if self.done {
            return;
        }
        self.done = true;
        self.handle.restore(self.entry.clone());
        self.handle.request(Request::Pop);
    }
}

impl ScreenLogic for Palette {
    fn sound_trigger(
        &mut self,
        _: &blackbox_feng::Runtime,
        _: blackbox_feng::PackageId,
        _: u32,
        cue: Option<i32>,
    ) -> Option<i32> {
        cue.filter(|id| {
            !matches!(id, 41 | 42)
                || (self.color() != 1 && (!matches!(self.page, Page::Paint { color: 2..=4, .. }) || self.channels > 1))
        })
    }

    fn covers_screens(&self) -> bool {
        true
    }
    fn start(&mut self, cx: &mut Cx) {
        self.listed = self.takes_list(cx);
        if matches!(self.page, Page::GaugeColors { .. }) {
            super::gauge_preview::show(cx);
        }
        self.objects = (1..=80).filter_map(|index| cx.named(&format!("Color_{index}"))).collect();
        if matches!(self.page, Page::GaugeColors { .. }) {
            let mut layers = IconStrip::new(
                [0x70f5_6628, 0xbf66_82c9, 0xcc9e_1ce4].into_iter().map(|texture| Face::new(texture, true)).collect(),
                WHITE,
            );
            layers.build(cx);
            layers.open(cx, layers.first());
            self.layers = Some(layers);
        }
        self.rebuild(cx);
        if matches!(self.page, Page::Paint { color: 2..=4, .. } | Page::GaugeColors { .. }) {
            for channel in 0..self.channels {
                self.channel = channel;
                self.rebuild(cx);
                self.cursors[channel] = self.picked;
            }
            self.channel = 0;
            self.rebuild(cx);
        }
        if matches!(self.page, Page::Paint { color: 2..=4, .. }) {
            for hash in [0x2c3c_c2d3, 0x5363_9a10] {
                cx.hide(hash, self.channels < 2);
            }
            if self.channels > 1 {
                cx.rt.post_to_package(cx.package, 0x1a72_40f3);
            }
        }
        self.handle.enter(self.page);
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        if self.done {
            return;
        }
        if matches!(self.page, Page::GaugeColors { .. }) {
            match message {
                PAD_LEFT => {
                    self.change_finish(cx, -1);
                    return;
                }
                PAD_RIGHT => {
                    self.change_finish(cx, 1);
                    return;
                }
                PAD_UP => {
                    self.shift(cx, -1);
                    return;
                }
                PAD_DOWN => {
                    self.shift(cx, 1);
                    return;
                }
                _ => {}
            }
        }
        match message {
            crate::frontend::ids::INIT_COMPLETE => {
                cx.rt.post_to_package(cx.package, crate::frontend::ids::INPUT_ENABLE)
            }
            PAD_LEFT => self.shift(cx, -1),
            PAD_RIGHT => self.shift(cx, 1),
            PAD_UP => self.shift(cx, -20),
            PAD_DOWN => self.shift(cx, 20),
            PAD_LTRIGGER => self.change_finish(cx, -1),
            PAD_RTRIGGER => self.change_finish(cx, 1),
            PAD_ACCEPT | BUTTON_PRESSED => {
                self.choose(cx, self.picked);
                self.add(cx);
            }
            PAD_BACK => self.close(),
            PAD_START => {
                self.handle.show_cart();
            }
            _ => {}
        }
    }

    fn resume(&mut self, cx: &mut Cx) {
        if matches!(self.page, Page::GaugeColors { .. }) {
            super::gauge_preview::show(cx);
        }
        if matches!(self.page, Page::Paint { color: 0 | 2..=4, .. })
            && let Some(group) = cx.object(0x2c52_6172)
        {
            cx.rt.run_script(group, 0x5079_c8f8);
        }
        self.done = false;
        self.refresh(cx);
        self.handle.enter(self.page);
    }
    fn pad_pressed(&mut self, cx: &mut Cx, bits: u32) {
        // The native HUD swatches have no BUTTON_PRESSED/PAD_ACCEPT response.
        if matches!(self.page, Page::GaugeColors { .. }) && bits & blackbox_feng::runtime::pad::ACCEPT != 0 {
            self.choose(cx, self.picked);
            self.add(cx);
        }
        if bits & blackbox_feng::runtime::pad::BUTTON0 != 0 {
            self.handle.request(Request::Push(Page::Showcase));
        }
    }

    fn vertical(&self) -> bool {
        self.listed
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        self.listed.then(|| self.colour_page())
    }

    fn pick_row(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        self.pick(cx, row, pick);
    }

    fn click(&mut self, cx: &mut Cx, point: Vec2) -> bool {
        self.click_palette(cx, point)
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        if let Some(layers) = &mut self.layers {
            layers.tick(dt);
        }
        self.refresh(cx);
    }
    fn footer(&self) -> Footer {
        Footer::GarageParts
    }
}
