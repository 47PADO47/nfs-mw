//! The frame every panel stands in: the panels as tabs, a search field, the pages at the left, the rows, and a footer that says what
//! the row under the pointer or in focus does.
use egui::{Context, FontId, Id, Key, Modifiers, Order, Rect, Sense, Stroke, StrokeKind, Ui, UiBuilder, pos2, vec2};

use super::look::{self, Look};
use super::{Help, State, changed, keys, with};
use crate::devtools::panels::{Panel, Request};

/// The tabs, in the order the triggers walk them.
const TABS: [Panel; 7] =
    [Panel::Menu, Panel::ExtraOptions, Panel::Garage, Panel::GraphicsLab, Panel::Vehicle, Panel::Mods, Panel::Console];
const MARGIN: f32 = 10.0;
const RAIL: f32 = 112.0;
const WIDTH: f32 = 580.0;
const WIDTHS: std::ops::RangeInclusive<f32> = 440.0..=1100.0;

/// Where the panel stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Dock {
    /// Down the left side, over the full height: the game stays in view beside it.
    Left,
    /// Across the top half.
    Top,
}

/// A panel, before it is drawn.
pub(crate) struct Shell<'a> {
    pub panel: Panel,
    /// The pages of the panel; none for a panel of one page.
    pub sections: &'a [&'a str],
    /// A short state at the right of the search field.
    pub status: String,
    /// What the last change said, shown while no row is pointed at.
    pub message: Option<&'a str>,
    pub dock: Dock,
}

/// Ask for another panel from within one.
pub(crate) fn request(ctx: &Context, request: Request) {
    with(ctx, |state| state.request = Some(request));
}

/// What the panels asked for since the last call: another tab, or to close.
pub(crate) fn take_request(ctx: &Context) -> Option<Request> {
    with(ctx, |state| state.request.take())
}

/// How far in from the left edge the overlays start, so they stand beside a docked panel.
pub(crate) fn inset(ctx: &Context) -> f32 {
    with(ctx, |state| state.dock.0.max(state.dock.1))
}

/// Forget what is searched, as when a row of the search led to a page. Says whether anything was.
pub(crate) fn leave_search(ctx: &Context) -> bool {
    with(ctx, |state| {
        let searched = !state.typed.is_empty();
        state.turn();
        searched
    })
}

/// What is typed in the search field.
pub(crate) fn searched(ctx: &Context) -> String {
    with(ctx, |state| state.typed.clone())
}

/// Search for `text` as if it were typed.
pub(crate) fn search_for(ctx: &Context, text: &str) {
    with(ctx, |state| {
        state.turn();
        state.typed = text.to_owned();
        state.query = text.trim().to_lowercase();
    });
}

/// Whether a controller drives the panels.
pub(crate) fn pad(ctx: &Context) -> bool {
    with(ctx, |state| state.pad)
}

/// Start a pass: what the rows of the last one said becomes the footer's text.
pub(in crate::devtools) fn begin_pass(ctx: &Context, pad: bool) {
    with(ctx, |state| {
        state.pad = pad;
        state.dock = (0.0, state.dock.0);
        state.shown = state.hovered.take().or(state.focused.take());
        state.focused = None;
        state.needs = None;
        state.used.clear();
        state.heading = None;
        state.panel = (None, state.panel.0);
    });
}

impl State {
    /// Leave what was picked from all pages: another page or panel comes up.
    fn turn(&mut self) {
        self.query.clear();
        self.typed.clear();
        self.changed = None;
    }
}

impl Shell<'_> {
    /// Draw the panel. `section` is the page on show; `strip` draws over the rows and stays while they scroll.
    pub(crate) fn show(
        self,
        ctx: &Context,
        section: &mut usize,
        strip: impl FnOnce(&mut Ui),
        rows: impl FnOnce(&mut Ui, usize),
    ) {
        let rect = self.rect(ctx);
        self.open(ctx, rect);
        self.keys(ctx, section);
        egui::Area::new(Id::new(("devtools_shell", self.panel.word())))
            .order(Order::Middle)
            .fixed_pos(rect.min)
            .constrain(false)
            .fade_in(false)
            .show(ctx, |ui| {
                ui.allocate_rect(rect, Sense::hover());
                if with(ctx, |state| state.peek) {
                    ui.multiply_opacity(0.0);
                }
                ui.set_clip_rect(rect);
                let look = Look::of(ui.visuals());
                let visuals = ui.visuals();
                let line = Stroke::new(1.0, look.line);
                ui.painter().rect(rect, visuals.window_corner_radius, visuals.window_fill, line, StrokeKind::Inside);
                self.edge(ui, rect);
                let inner = rect.shrink(8.0);
                let row = look::row_height(ui);
                let tabs = Rect::from_min_size(inner.min, vec2(inner.width(), row * 1.15));
                self.tabs(ui, tabs, &look);
                let head = Rect::from_min_size(tabs.left_bottom() + vec2(0.0, 8.0), vec2(inner.width(), row));
                self.head(ui, head, &look);
                let foot = self.foot_height(ui);
                let body = Rect::from_min_max(head.left_bottom() + vec2(0.0, 8.0), inner.max - vec2(0.0, foot + 6.0));
                let foot = Rect::from_min_max(pos2(inner.left(), inner.bottom() - foot), inner.max);
                self.body(ui, body, section, &look, strip, rows);
                self.foot(ui, foot, &look);
            });
    }

    fn rect(&self, ctx: &Context) -> Rect {
        let screen = ctx.content_rect().shrink(MARGIN);
        if self.dock == Dock::Top {
            return Rect::from_min_size(screen.min, vec2(screen.width(), screen.height() * 0.5));
        }
        let width = with(ctx, |state| state.width).unwrap_or(WIDTH);
        let width = width.clamp(*WIDTHS.start(), *WIDTHS.end()).min(screen.width());
        Rect::from_min_size(screen.min, vec2(width, screen.height()))
    }

    /// Note the panel, and give its first row the focus when a controller opened it.
    fn open(&self, ctx: &Context, rect: Rect) {
        with(ctx, |state| {
            if state.panel.0 != Some(self.panel) && state.panel.1 != Some(self.panel) {
                state.focus_first = state.pad;
                state.turn();
            }
            state.panel.0 = Some(self.panel);
            state.scope = Some(Id::new(self.panel.word()));
            state.rows = 0;
            if self.dock == Dock::Left {
                state.dock.0 = rect.right();
            }
        });
    }

    fn keys(&self, ctx: &Context, section: &mut usize) {
        // Ctrl and an arrow move by words in a text field.
        let typing = ctx.text_edit_focused();
        let press = |key: Key, with_ctrl: Key| {
            ctx.input_mut(|i| {
                i.consume_key(Modifiers::NONE, key) || (!typing && i.consume_key(Modifiers::CTRL, with_ctrl))
            })
        };
        let panels = (press(keys::PREVIOUS_PANEL, Key::ArrowLeft), press(keys::NEXT_PANEL, Key::ArrowRight));
        let pages = (press(keys::PREVIOUS_SECTION, Key::ArrowUp), press(keys::NEXT_SECTION, Key::ArrowDown));
        let search = ctx.input_mut(|i| i.consume_key(Modifiers::CTRL, Key::F));
        if let Some(panel) = step(TABS.iter().position(|tab| *tab == self.panel), TABS.len(), panels) {
            with(ctx, |state| state.request = Some(Request::Open { panel: TABS[panel], from_menu: false }));
        }
        // The page of the changes comes after the panel's own.
        let own = self.sections.len();
        let at = match super::only_changed(ctx) {
            true => own,
            false => *section,
        };
        let count = own + usize::from(own > 1);
        if let Some(page) = step(Some(at), count, pages) {
            leave_focus(ctx);
            self.turn(ctx, section, page);
            with(ctx, |state| state.focus_first = true);
        }
        if search && !self.sections.is_empty() {
            ctx.memory_mut(|memory| memory.request_focus(search_id()));
        }
        let lost = ctx.memory(|memory| memory.focused().is_none());
        if lost && ctx.input(|i| i.key_pressed(Key::ArrowDown) && i.modifiers.is_none()) {
            with(ctx, |state| state.focus_first = true);
            // egui would step on from the first row in the same pass.
            ctx.memory_mut(|memory| memory.move_focus(egui::FocusDirection::None));
        }
    }

    /// Go to a page: one of the panel's own, or the one of the changes after them.
    fn turn(&self, ctx: &Context, section: &mut usize, page: usize) {
        let changes = page >= self.sections.len();
        if !changes {
            *section = page;
        }
        with(ctx, |state| {
            state.turn();
            state.changed = changes.then(Default::default);
        });
    }

    /// The right edge drags to a new width; a double click puts the first one back.
    fn edge(&self, ui: &Ui, rect: Rect) {
        if self.dock != Dock::Left {
            return;
        }
        let place = Rect::from_min_max(pos2(rect.right() - 6.0, rect.top()), rect.max);
        let edge = ui.interact(place, Id::new("devtools_shell_edge"), Sense::CLICK | Sense::DRAG);
        let edge = edge.on_hover_and_drag_cursor(egui::CursorIcon::ResizeHorizontal);
        if let Some(at) = edge.interact_pointer_pos().filter(|_| edge.dragged()) {
            with(ui.ctx(), |state| state.width = Some(at.x - rect.left()));
        }
        if edge.double_clicked() {
            with(ui.ctx(), |state| state.width = None);
        }
    }

    fn tabs(&self, ui: &Ui, rect: Rect, look: &Look) {
        let close = Rect::from_min_max(pos2(rect.right() - rect.height(), rect.top()), rect.max);
        let width = (close.left() - rect.left() - 4.0) / TABS.len() as f32;
        let width = width.min(150.0);
        let body = look::body(ui);
        for (at, panel) in TABS.into_iter().enumerate() {
            let tab = Rect::from_min_size(rect.min + vec2(at as f32 * width, 0.0), vec2(width - 4.0, rect.height()));
            let response = ui.interact(tab, Id::new(("devtools_tab", at)), Sense::CLICK);
            let on = panel == self.panel;
            if response.clicked() && !on {
                let request = Request::Open { panel, from_menu: false };
                with(ui.ctx(), |state| state.request = Some(request));
            }
            let (fill, ink) = match (on, response.hovered()) {
                (true, _) => (look.accent, look.on_accent),
                (false, true) => (look.hover, look.text),
                (false, false) => (look.control, look.muted),
            };
            ui.painter().rect_filled(tab, ui.visuals().widgets.inactive.corner_radius, fill);
            let name = ui.painter().layout_no_wrap(panel.tab().to_owned(), body.clone(), ink);
            let key = ui.painter().layout_no_wrap(
                panel.key().to_owned(),
                FontId::proportional(body.size * 0.72),
                ink.gamma_multiply(0.7),
            );
            let both = name.size().x + key.size().x + 6.0;
            let shows_key = both < tab.width() - 6.0;
            let used = match shows_key {
                true => both,
                false => name.size().x,
            };
            let start = tab.center().x - used / 2.0;
            let after = start + name.size().x + 6.0;
            ui.painter().galley(pos2(start, tab.center().y - name.size().y / 2.0), name, ink);
            if shows_key {
                ui.painter().galley(pos2(after, tab.center().y - key.size().y / 2.0), key, ink);
            }
        }
        let response = ui.interact(close, Id::new("devtools_close"), Sense::CLICK);
        let ink = match response.hovered() {
            true => look.text,
            false => look.muted,
        };
        look::cross(ui, close.center(), 10.0, ink);
        if response.clicked() {
            with(ui.ctx(), |state| state.request = Some(Request::CloseAll));
        }
    }

    fn head(&self, ui: &mut Ui, rect: Rect, look: &Look) {
        let status = ui.painter().layout_no_wrap(self.status.clone(), look::small(ui), look.muted);
        let edge = rect.right() - status.size().x;
        ui.painter().galley(pos2(edge - 4.0, rect.center().y - status.size().y / 2.0), status, look.muted);
        if self.sections.is_empty() {
            let title = FontId::proportional(look::body(ui).size * 1.15);
            ui.painter().text(
                rect.left_center() + vec2(6.0, 0.0),
                egui::Align2::LEFT_CENTER,
                self.panel.label(),
                title,
                look.text,
            );
            return;
        }
        let mut typed = with(ui.ctx(), |state| state.typed.clone());
        let field = Rect::from_min_max(rect.min, pos2((edge - 16.0).min(rect.left() + 300.0), rect.bottom()));
        let edit = look::field(&mut typed)
            .id(search_id())
            .hint_text(format!("Search {}", self.panel.label().to_lowercase()))
            .vertical_align(egui::Align::Center)
            .desired_width(field.width());
        let response = ui.put(field, edit);
        // Escape takes the focus away before the field is drawn.
        let used = response.has_focus() || response.lost_focus();
        if used && ui.input(|i| i.key_pressed(Key::Escape)) {
            typed.clear();
        }
        with(ui.ctx(), |state| {
            state.query = typed.trim().to_lowercase();
            if !state.query.is_empty() {
                state.changed = None;
            }
            state.typed = typed;
        });
    }

    fn body(
        &self,
        ui: &mut Ui,
        rect: Rect,
        section: &mut usize,
        look: &Look,
        strip: impl FnOnce(&mut Ui),
        rows: impl FnOnce(&mut Ui, usize),
    ) {
        let changes = super::only_changed(ui.ctx());
        let searching = super::searching(ui.ctx()) && !changes;
        let mut left = rect.left();
        if self.sections.len() > 1 {
            let rail = Rect::from_min_size(rect.min, vec2(RAIL, rect.height()));
            self.rail(ui, rail, section, look, searching || changes);
            left = rail.right() + 10.0;
            ui.painter().vline(left - 5.0, rect.y_range(), Stroke::new(1.0, look.line));
        }
        let page = *section;
        // The place in the kit's memory: the picked rows of all pages are a page of their own.
        let place = match (changes, searching) {
            (true, _) => usize::MAX,
            (_, true) => 0,
            (false, false) => page,
        };
        let rect = Rect::from_min_max(pos2(left, rect.top()), rect.max);
        with(ui.ctx(), |state| {
            let scope = Some(Id::new((self.panel.word(), place)));
            state.scope = scope;
            // Another page, however it came up: the controller starts at its first row.
            if state.page != scope {
                state.focus_first |= state.pad && !searching;
                state.page = scope;
            }
        });
        ui.scope_builder(UiBuilder::new().max_rect(rect), |ui| {
            ui.set_clip_rect(rect);
            strip(ui);
            if self.dock == Dock::Top {
                rows(ui, page);
                return;
            }
            let id = Id::new((self.panel.word(), place, searching));
            let area = egui::ScrollArea::vertical().id_salt(id).auto_shrink([false, false]);
            crate::devtools::pad_nav::scrolled(area, ui, |ui| {
                ui.spacing_mut().item_spacing.y = 1.0;
                let scroll = with(ui.ctx(), |state| std::mem::take(&mut state.scroll));
                if scroll != 0.0 {
                    ui.scroll_with_delta(vec2(0.0, scroll));
                }
                rows(ui, page);
                if (searching || changes) && with(ui.ctx(), |state| state.rows) == 0 {
                    let empty = match changes {
                        true => "Everything is at its default.",
                        false => "Nothing matches.",
                    };
                    ui.add_space(12.0);
                    ui.vertical_centered(|ui| ui.weak(empty));
                }
                ui.add_space(8.0);
            });
        });
    }

    fn rail(&self, ui: &Ui, rect: Rect, section: &mut usize, look: &Look, picked: bool) {
        let height = look::row_height(ui) * 1.08;
        let changes = super::only_changed(ui.ctx());
        let own = self.sections.len();
        for (at, name) in self.sections.iter().copied().chain([changed::NAME]).enumerate() {
            let gap = height * 0.4 * f32::from(u8::from(at == own));
            let entry =
                Rect::from_min_size(rect.min + vec2(0.0, at as f32 * height + gap), vec2(rect.width(), height - 2.0));
            let response = ui.interact(entry, Id::new(("devtools_page", self.panel.word(), at)), Sense::CLICK);
            if response.clicked() {
                self.turn(ui.ctx(), section, at);
            }
            let on = match at == own {
                true => changes,
                false => at == *section && !picked,
            };
            let radius = ui.visuals().widgets.inactive.corner_radius;
            if on || response.hovered() {
                let fill = match on {
                    true => look.accent.gamma_multiply(0.18),
                    false => egui::Color32::from_white_alpha(9),
                };
                ui.painter().rect_filled(entry, radius, fill);
            }
            let ink = match (on, response.hovered()) {
                (true, _) => look.accent,
                (false, true) => look.text,
                (false, false) => look.muted,
            };
            let start = entry.left_center() + vec2(10.0, 0.0);
            ui.painter().text(start, egui::Align2::LEFT_CENTER, name, look::body(ui), ink);
        }
    }

    fn foot_height(&self, ui: &Ui) -> f32 {
        let lines = match self.dock {
            Dock::Left => 5.0,
            Dock::Top => 1.4,
        };
        (look::small(ui).size * 1.35 * lines).round()
    }

    /// What the row does, or what the last change said; and the keys.
    fn foot(&self, ui: &Ui, rect: Rect, look: &Look) {
        ui.painter().hline(rect.x_range(), rect.top() - 3.0, Stroke::new(1.0, look.line));
        let small = look::small(ui);
        let (pad, shown) = with(ui.ctx(), |state| (state.pad, state.shown.clone()));
        let hint = match (self.dock, pad) {
            (Dock::Top, _) => "Enter run    Tab complete    Up Down history    Esc close",
            (_, true) => "A select    B back    X reset    LB RB page    LT RT panel    hold Y to see the game",
            (_, false) => "Arrows move and change    Enter select    Backspace reset    Ctrl+F search    Esc back",
        };
        let bottom = rect.left_bottom() + vec2(4.0, 0.0);
        ui.painter().text(bottom, egui::Align2::LEFT_BOTTOM, hint, small.clone(), look.faint);
        if self.dock == Dock::Top {
            return;
        }
        let (title, text, ink) = match (shown, self.message) {
            (Some(Help { title, text, .. }), _) if !text.is_empty() => (title, text, look.text),
            (_, Some(message)) => (String::new(), message.to_owned(), look.accent),
            _ => return,
        };
        let mut job = egui::text::LayoutJob::default();
        let format = |ink| egui::TextFormat::simple(small.clone(), ink);
        if !title.is_empty() {
            job.append(&title, 0.0, format(look.accent));
        }
        job.append(&text, if title.is_empty() { 0.0 } else { 8.0 }, format(ink));
        job.wrap.max_width = rect.width() - 8.0;
        job.wrap.max_rows = 3;
        let galley = ui.painter().layout_job(job);
        ui.painter().galley(rect.min + vec2(4.0, 4.0), galley, ink);
    }
}

fn search_id() -> Id {
    Id::new("devtools_search")
}

fn leave_focus(ctx: &Context) {
    ctx.memory_mut(|memory| {
        if let Some(id) = memory.focused() {
            memory.surrender_focus(id);
        }
    });
}

/// The place before or after `at` in a list of `count`, round the ends, when one of the two was asked.
fn step(at: Option<usize>, count: usize, (back, forward): (bool, bool)) -> Option<usize> {
    let at = at.filter(|_| count > 1 && back != forward)?;
    Some(match forward {
        true => (at + 1) % count,
        false => (at + count - 1) % count,
    })
}
