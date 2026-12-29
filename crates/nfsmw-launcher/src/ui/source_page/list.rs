use super::{Browser, Catalog, Category, ScrollArea, Status, Tone, Ui, size, theme, widgets};
use crate::i18n::t;
use crate::ui::mods;
use eframe::egui::{self, RichText, Sense, vec2};
use std::collections::BTreeMap;

impl Browser {
    pub(super) fn filters(&mut self, ui: &mut Ui, catalog: &Catalog<'_>) -> Vec<usize> {
        let mut counts = BTreeMap::new();
        for entry in &catalog.list.mods {
            *counts.entry(Category::parse(&entry.category).unwrap_or_default()).or_insert(0usize) += 1;
        }
        let mut categories = vec![(None, t!("all-categories"))];
        categories.extend(counts.into_iter().map(|(cat, count)| {
            (Some(cat), t!("category-count", name = crate::i18n::tables::category(cat), count = count))
        }));
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(5., 4.);
            let width = (ui.available_width() - 612.).clamp(112., 300.);
            ui.add_sized(
                vec2(width, 30.),
                egui::TextEdit::singleline(&mut self.search)
                    .hint_text(RichText::new(t!("mods-search")).color(theme::QUIET))
                    .font(theme::body(16.))
                    .vertical_align(egui::Align::Center),
            );
            mods::category(ui, &categories, &mut self.category);
            for (status, label) in [
                (Status::All, t!("sources-all")),
                (Status::New, t!("sources-new")),
                (Status::Update, t!("updates")),
                (Status::Installed, t!("installed")),
            ] {
                if mods::filter_button(ui, &label, self.status == status) {
                    self.status = status;
                }
            }
        });
        let word = self.search.trim().to_lowercase();
        let shown: Vec<_> = catalog
            .list
            .mods
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                self.category.is_none_or(|cat| Some(cat) == Category::parse(&item.category))
                    && (self.status == Status::All || self.status.accepts(item.status(catalog.library)))
                    && (word.is_empty()
                        || [&item.name, &item.description, &item.id]
                            .into_iter()
                            .chain(&item.authors)
                            .any(|value| value.to_lowercase().contains(&word)))
            })
            .map(|(n, _)| n)
            .collect();
        if !shown.contains(&self.selected)
            && let Some(&first) = shown.first()
        {
            self.selected = first;
        }
        shown
    }

    pub(super) fn controls(&mut self, ui: &mut Ui, catalog: &Catalog<'_>, shown: &[usize]) -> bool {
        let mut install = false;
        ui.horizontal(|ui| {
            let checked = shown.iter().filter(|n| self.marks.order.contains(n)).count();
            let all = checked > 0 && shown.iter().all(|n| self.marks.order.contains(n) || self.skipped.contains_key(n));
            let mut selected = all;
            let response = ui.add_enabled(
                !shown.is_empty(),
                egui::Checkbox::new(&mut selected, RichText::new(t!("sources-select-all")).font(theme::strong(16.)))
                    .indeterminate(!all && checked > 0),
            );
            if response.clicked() {
                self.report = None;
                self.skipped.clear();
                match all {
                    true => {
                        if let Err(why) = catalog.clear_visible(&mut self.marks, shown) {
                            self.skipped.insert(self.selected, why);
                        }
                    }
                    false => self.skipped = catalog.select_all(&mut self.marks, shown),
                }
            }
            let count = self.marks.order.len();
            let skipped = shown.iter().filter(|n| self.skipped.contains_key(n)).count();
            let info = match skipped {
                0 => t!("sources-count", shown = shown.len(), marked = count),
                _ => t!("sources-count-skipped", shown = shown.len(), marked = count, skipped = skipped),
            };
            widgets::quiet(ui, info);
            if self.setup {
                return;
            }
            let total = self.marks.order.iter().map(|&n| catalog.list.mods[n].size).sum();
            let label = match count {
                0 => t!("sources-install-marked"),
                _ => t!("sources-install-count", count = count, size = size(total)),
            };
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                ui.add_enabled_ui(count > 0, |ui| {
                    install = widgets::button_sized(ui, Tone::Main, label, 16.).clicked();
                });
            });
        });
        install
    }

    pub(super) fn rows(&mut self, ui: &mut Ui, catalog: &Catalog<'_>, shown: &[usize]) {
        ui.spacing_mut().item_spacing.y = 4.;
        ScrollArea::vertical()
            .id_salt(("packages", &self.search, self.category.map(Category::label), self.status))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if shown.is_empty() {
                    widgets::quiet(ui, t!("mods-no-match"));
                }
                for &n in shown {
                    let item = &catalog.list.mods[n];
                    ui.push_id(n, |ui| {
                        let mut marked = self.marks.order.contains(&n);
                        let (rect, response) =
                            ui.allocate_exact_size(vec2(ui.available_width() - 14., 45.), Sense::click());
                        mods::row_background(ui, &response, self.selected == n);
                        let check = egui::Rect::from_center_size(rect.left_center() + vec2(24., 0.), vec2(32., 34.));
                        let unavailable = catalog.blocked_game(item);
                        let mut box_ui = ui.new_child(egui::UiBuilder::new().max_rect(check));
                        if unavailable.is_some() {
                            box_ui.disable();
                        }
                        let toggle = box_ui.place(check, egui::Checkbox::without_text(&mut marked));
                        toggle.widget_info(|| {
                            egui::WidgetInfo::selected(egui::WidgetType::Checkbox, ui.is_enabled(), marked, &item.name)
                        });
                        if response.clicked() {
                            response.request_focus();
                        }
                        if toggle.clicked() {
                            toggle.request_focus();
                            self.report = None;
                            self.skipped.clear();
                            if let Err(reason) = catalog.toggle(&mut self.marks, n) {
                                self.skipped.insert(n, reason);
                            }
                        }
                        if response.clicked() || response.gained_focus() || toggle.gained_focus() || toggle.clicked() {
                            self.selected = n;
                        }
                        let left = rect.left_center() + vec2(46., 0.);
                        let right = rect.right_center() - vec2(10., 0.);
                        let width =
                            rect.width() - 56. - mods::game_tag(ui, right, item.installs.keys(), catalog.places);
                        let missing = item.missing_game(catalog.places).is_some();
                        let note = match item.status(catalog.library) {
                            Status::Update => t!("update"),
                            Status::Installed => t!("installed"),
                            _ => super::category_name(item),
                        };
                        let (label, ink) = match (
                            self.report.as_ref().and_then(|r| r.failed.get(&item.id)),
                            self.skipped.get(&n),
                            self.marks.needed_by.get(&n),
                        ) {
                            (Some(_), _, _) => (t!("sources-failed-details"), theme::DANGER),
                            (_, Some(reason), _) => (reason.clone(), theme::CAUTION),
                            (_, _, Some(&parent)) => {
                                (t!("sources-needed-by", name = &catalog.list.mods[parent].name), theme::SIGNAL)
                            }
                            // The tag says it already.
                            _ if unavailable.is_some() && !missing => (unavailable.unwrap_or_default(), theme::CAUTION),
                            _ if item.blocked() => (t!("sources-has-code"), theme::CAUTION),
                            _ => (format!("{note}   /   {}", size(item.size)), theme::QUIET),
                        };
                        widgets::line(ui, left - vec2(0., 9.), width, &item.name, theme::strong(15.5), theme::TEXT);
                        widgets::line(ui, left + vec2(0., 10.), width, &label, theme::body(13.), ink);
                    });
                }
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use eframe::egui::{Context, Event, Key, Modifiers, PointerButton, RawInput, Rect, pos2};

    #[test]
    fn sources_row_focus_does_not_mark_and_enter_toggles_the_checkbox() {
        let ctx = Context::default();
        theme::install(&ctx);
        let mut browser = Browser::default();
        let library = crate::library::Library::default();
        let scratch = tempfile::tempdir().unwrap();
        let path = scratch.path().join("mods.json");
        let entries: Vec<_> = ["grass", "trees"]
            .iter()
            .map(|name| {
                serde_json::json!({
                    "name":name,"id":name,"description":"Foliage","version":"1.0.0","authors":["Team"],
                    "license":"CC0","category":"world","package":"pack.zip","size":1,"sha256":"0".repeat(64)
                })
            })
            .collect();
        std::fs::write(&path, serde_json::json!({"format":1,"mods":entries}).to_string()).unwrap();
        let list =
            crate::sources::example(&path, crate::sources::Repo::parse("https://github.com/Test/Content").unwrap())
                .unwrap();
        let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
        let draw = |browser: &mut Browser, events: Vec<Event>| {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(320., 200.))),
                events,
                ..Default::default()
            };
            ctx.run_ui(input, |ui| browser.rows(ui, &catalog, &[0, 1])).textures_delta.clear();
        };
        let click = |browser: &mut Browser, x| {
            let pos = pos2(x, 71.);
            for pressed in [true, false] {
                draw(
                    browser,
                    vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ],
                );
            }
        };
        draw(&mut browser, vec![]);
        click(&mut browser, 130.);
        assert_eq!(browser.selected, 1);
        assert!(browser.marks.order.is_empty());
        click(&mut browser, 24.);
        assert_eq!(browser.marks.order, [1]);
        let key = |pressed| Event::Key {
            key: Key::Enter,
            physical_key: None,
            pressed,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        draw(&mut browser, vec![key(true), key(false)]);
        assert!(browser.marks.order.is_empty());
    }
}
