//! The rap sheet for a look that lays it out itself (`ListScreen::RapSheet`, `MenuStyle::RapSheet`) **[ours]**. The
//! original's eleven screens are four lists here: the pages, whose figures are read beside their row without opening them,
//! the player's cars, the top pursuits and the rankings. The login has nothing to ask, so it goes straight on.
//!
//! [`Desk`] stands over a screen's own logic. That logic runs as it always did in a look that draws the package, and is
//! only started, never heard, in one that draws the list: the package still plays its scripts behind it.

mod sheets;
pub mod warrant;

use blackbox_feng::ids::{PAD_ACCEPT, PAD_BACK, PAD_DOWN, PAD_LEFT};
use blackbox_feng::runtime::pad;
use blackbox_feng::{PackageId, Runtime};
use nfsmw_career::rapsheet::{Page, back_target, main_button_page};

use super::main_page::MEMORY_KEY;
use super::pages::common::{load_views, remembered, store_views};
use super::{is_file, open};
use crate::career::CareerHandle;
use crate::frontend::logic::{Cx, Footer, ListScreen, Pick, ScreenLogic};
use crate::ui::UiAssets;
use crate::ui::theme::MenuList;
use crate::ui::theme::custom::menu::tabs::FIRST_TAB;
use crate::ui::theme::remastered::menu::layout::window_start;

/// What goes to the other half of the rankings: left and right as on the package's page, and the keys of the tabs.
const VIEWS: u32 = pad::LEFT | pad::RIGHT | pad::LTRIGGER | pad::RTRIGGER;

/// Which list a screen is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    /// The two login screens: no list of their own.
    Login,
    Main,
    Vehicles,
    TopPursuits,
    Rankings,
}

impl Kind {
    /// The page the list stands for.
    fn page(self) -> Page {
        match self {
            Kind::Login => Page::Login,
            Kind::Main => Page::Main,
            Kind::Vehicles => Page::Vehicles,
            Kind::TopPursuits => Page::TopPursuits,
            Kind::Rankings => Page::Rankings,
        }
    }
}

/// The list over one screen of the rap sheet, before it has that screen's logic.
pub struct Desk<L = ()> {
    inner: L,
    kind: Kind,
    listed: bool,
    /// The selected row and the first one shown.
    at: usize,
    list: Option<MenuList>,
    /// The next page was asked for.
    leaving: bool,
}

impl Desk {
    /// The list of the screen `name` (lower case), `None` for one whose content another list has.
    pub fn of(name: &str) -> Option<Self> {
        let kinds = [
            (Page::Login, Kind::Login),
            (Page::Login2, Kind::Login),
            (Page::Main, Kind::Main),
            (Page::Vehicles, Kind::Vehicles),
            (Page::TopPursuits, Kind::TopPursuits),
            (Page::Rankings, Kind::Rankings),
        ];
        let kind = kinds.into_iter().find(|(page, _)| is_file(name, *page))?.1;
        Some(Self { inner: (), kind, listed: false, at: 0, list: None, leaving: false })
    }

    /// A login page: a list with no rows, which goes straight on.
    pub fn blank() -> MenuList {
        sheets::blank()
    }

    /// The list over `logic`.
    pub fn over(self, logic: Box<dyn ScreenLogic>) -> Desk<Box<dyn ScreenLogic>> {
        Desk { inner: logic, kind: self.kind, listed: false, at: 0, list: None, leaving: false }
    }
}

impl<L> Desk<L> {
    /// The page behind the selected row, for the rows that have more than their sheet shows.
    fn behind(&self) -> Option<Page> {
        let page = main_button_page(u8::try_from(self.at + 1).ok()?);
        let further = matches!(page, Page::Vehicles | Page::TopPursuits | Page::Rankings);
        (self.kind == Kind::Main && further).then_some(page)
    }
}

impl Desk<Box<dyn ScreenLogic>> {
    /// Makes the list again, the selection on the row `self.at`.
    fn fill(&mut self, cx: &Cx) {
        let first = self.list.as_ref().map_or(0, |list| list.first);
        let lifetime = load_views(cx).page_lifetime;
        let list = CareerHandle::shared().with(|career| match self.kind {
            Kind::Login => sheets::blank(),
            Kind::Main => sheets::main(career, self.at),
            Kind::Vehicles => sheets::vehicles(career, self.at),
            Kind::TopPursuits => sheets::top_pursuits(career, self.at),
            Kind::Rankings => sheets::rankings(career, self.at, lifetime),
        });
        let mut list = list.unwrap_or_else(sheets::blank);
        self.at = list.selected;
        list.first = window_start(first, self.at, list.entries.len());
        self.list = Some(list);
    }

    fn select(&mut self, cx: &mut Cx, row: usize) {
        if row == self.at {
            return;
        }
        self.at = row;
        if self.kind == Kind::Main {
            // The button numbers of the original's main page, so the package looks the same on the way back.
            cx.memory.insert(MEMORY_KEY.to_owned(), row + 1);
        }
        self.fill(cx);
    }

    /// Moves the selection by `by` rows, round the ends.
    fn step(&mut self, cx: &mut Cx, by: isize) {
        let count = self.list.as_ref().map_or(0, |list| list.entries.len());
        if count < 2 {
            return;
        }
        crate::audio::menu::request(PAD_DOWN);
        self.select(cx, (self.at as isize + by).rem_euclid(count as isize) as usize);
    }

    fn accept(&mut self, cx: &mut Cx) {
        let Some(page) = self.behind() else { return };
        crate::audio::menu::request(PAD_ACCEPT);
        self.go(cx, page);
    }

    fn back(&mut self, cx: &mut Cx) {
        crate::audio::menu::request(PAD_BACK);
        self.go(cx, back_target(self.kind.page()));
    }

    fn go(&mut self, cx: &mut Cx, page: Page) {
        self.leaving = true;
        cx.send(open(page));
    }

    /// The other of the two views the rankings have.
    fn toggle(&mut self, cx: &mut Cx) {
        if self.kind != Kind::Rankings {
            return;
        }
        crate::audio::menu::request(PAD_LEFT);
        let mut views = load_views(cx);
        views.toggle_page();
        store_views(cx, views);
        self.fill(cx);
    }
}

impl ScreenLogic for Desk<Box<dyn ScreenLogic>> {
    fn sound_trigger(&mut self, rt: &Runtime, package: PackageId, message: u32, cue: Option<i32>) -> Option<i32> {
        match self.listed {
            true => None,
            false => self.inner.sound_trigger(rt, package, message, cue),
        }
    }

    fn start(&mut self, cx: &mut Cx) {
        self.listed = cx.screen_list_look(ListScreen::RapSheet);
        self.inner.start(cx);
        if self.kind == Kind::Main {
            self.at = remembered(cx, MEMORY_KEY).unwrap_or(1).saturating_sub(1);
        }
        self.fill(cx);
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        self.listed = cx.screen_list_look(ListScreen::RapSheet);
        if self.listed && self.kind == Kind::Login && !self.leaving {
            self.go(cx, Page::Main);
        }
        self.inner.tick(cx, dt);
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        if !self.listed {
            self.inner.message(cx, message);
        }
    }

    fn pad_pressed(&mut self, cx: &mut Cx, bits: u32) {
        if !self.listed {
            return self.inner.pad_pressed(cx, bits);
        }
        if self.leaving {
            return;
        }
        match bits {
            bits if bits & pad::BACK != 0 => self.back(cx),
            bits if bits & pad::ACCEPT != 0 => self.accept(cx),
            bits if bits & pad::UP != 0 => self.step(cx, -1),
            bits if bits & pad::DOWN != 0 => self.step(cx, 1),
            bits if bits & VIEWS != 0 => self.toggle(cx),
            _ => {}
        }
    }

    fn scroll(&mut self, cx: &mut Cx, steps: i32) {
        match self.listed {
            true => self.step(cx, -steps as isize),
            false => self.inner.scroll(cx, steps),
        }
    }

    fn vertical(&self) -> bool {
        self.listed
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        self.list.clone().filter(|_| self.listed)
    }

    fn pick_row(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        let pressed = matches!(pick, Pick::Press(..));
        if self.leaving {
            return;
        }
        if row >= FIRST_TAB {
            if pressed {
                self.toggle(cx);
            }
            return;
        }
        self.select(cx, row);
        if pressed {
            self.accept(cx);
        }
    }

    fn footer(&self) -> Footer {
        match (self.listed, self.behind()) {
            (false, _) => self.inner.footer(),
            (true, Some(_)) => Footer::BackAccept,
            (true, None) => Footer::BackOnly,
        }
    }
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
