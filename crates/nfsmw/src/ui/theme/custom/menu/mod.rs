//! The Custom menus (`docs/specs/custom-hud/menus.md`): the main menu, the option categories, the pause menu, the safe
//! house, the option pages and the dialogs (PR 11a), and the key list, the EA Trax playlist, the credits, the Blacklist
//! with a rival's bio, and the LAN pages (PR 11b), written from scratch in the Custom tokens and the OS fonts. They read
//! the entries the frontend publishes for the list looks ([`MenuListCell`], `frontend/logic/look.rs`; the LAN pages
//! from the LAN cell) and draw nothing for a slot with no list, as the FEng screens keep running underneath.
//!
//! One component, [`CustomMenu`], draws the menu slots; what differs comes from the list itself: a dialog
//! (`MenuStyle::Dialog`) is a centred plate, the credits roll, the Blacklist and a rival's bio have pages of their own,
//! the pause menu dims the whole frozen world, a settings page (entries with values) has wider rows with a value
//! column, and the other menus are a list down the left of the content box.
//!
//! - [`layout`]: the places, shared with the frontend's hit tests.
//! - `shade`: the dark under the pages, which goes on from one page to the next.
//! - [`look`]: the `[custom_hud]` options the menus take (text size, motion reduction), carried in the skin.
//! - [`glide`]: the selection plate's glide from row to row.
//! - `list`, `value`, `keys`, `footer`, `dialog`: the parts of a screen; `keys` the key list's caps.
//! - `picture`: the game's icon beside an entry, drawn whatever the HUD theme is, with a pictogram for an entry without.
//! - `jukebox`, `credits`, [`blacklist`], `rival`: the playlist, the roll, the Blacklist and its card and bio page.
//! - [`report`]: the results of a race or a pursuit.
//! - [`showroom`]: a car select.
//! - `shop`: the marks, the money and the card of the pages of parts, races and messages; [`garage`]: the pages of the
//!   garage; `bars` the car's bars they share with [`showroom`]. [`tabs`]: the views a page is divided into.
//! - [`swatches`]: the garage's paint pages.
//! - `rival_sheet`: a rival beside the pages behind the Blacklist.
//! - `tracks`: the lists of races; [`letter`]: an open message; `record`: the rap sheet.
//! - `loading`: the loading screens.
//! - `cards`: the marker cards of a beaten rival; `story`: the pages that tell something and the title screen; `photo`: the
//!   photo of a won race and of a speed trap.
//! - [`lan`]: the LAN page (`LanMenu`), a list with the LAN's own lines round it.

mod backdrop;
mod bars;
pub mod blacklist;
mod brief;
mod cards;
mod count_out;
mod credits;
mod dialog;
mod event;
mod field;
mod footer;
pub mod garage;
pub mod glide;
mod jukebox;
mod keys;
pub mod lan;
pub mod layout;
pub mod letter;
mod list;
mod loading;
pub mod look;
mod pace;
mod photo;
mod picture;
#[cfg(test)]
pub(crate) use picture::menu_texture;
mod record;
pub mod report;
#[cfg(test)]
mod report_tests;
mod rival;
mod rival_bio;
mod rival_sheet;
#[cfg(test)]
mod screens_tests;
mod shade;
mod shop;
pub mod showroom;
mod story;
pub mod swatches;
pub mod tabs;
#[cfg(test)]
mod tests;
mod tracks;
mod value;

pub use blacklist::row_at as blacklist_row_at;
pub use cards::row_at as cards_row_at;
pub use dialog::row_at as dialog_row_at;
pub use event::row_at as event_row_at;
pub use footer::{footer_parts, hint_at};
pub use glide::GlideCell;
pub use lan::LanMenu;
pub use look::MenuLook;
pub use report::row_at as report_row_at;
pub use shade::SHADES;
pub use showroom::row_at as showroom_row_at;
pub use swatches::swatch_at;
pub use value::balance_at;

use blackbox_ui::{Component, DrawList, LayoutCx, Rect, SlotId, justify};

use self::blacklist::BlacklistFrame;
use self::layout::MenuFrame;
use self::pace::Pace;
use super::shape::{Rgba, Shape};
use super::text::Label;
use super::tokens::fade;
use crate::ui::theme::{ElementId, MenuList, MenuListCell, MenuStyle};

/// The slots the Custom menus draw from the menu list cell. The LAN page is drawn from its own cell ([`LanMenu`]).
pub const SLOTS: [ElementId; 20] = [
    ElementId::MainMenu,
    ElementId::Categories,
    ElementId::PauseMenu,
    ElementId::SafeHouseMenu,
    ElementId::OptionTable,
    ElementId::Dialog,
    ElementId::ControlsList,
    ElementId::Jukebox,
    ElementId::Credits,
    ElementId::Blacklist,
    ElementId::MemoryCard,
    ElementId::RaceResults,
    ElementId::CarLot,
    ElementId::Garage,
    ElementId::Loading,
    ElementId::Sms,
    ElementId::TrackSelect,
    ElementId::RapSheet,
    ElementId::RegionUnlock,
    ElementId::Photo,
];

/// Whether the Custom menus draw `slot`.
pub fn draws(slot: SlotId) -> bool {
    ElementId::from_slot(slot).is_some_and(|element| SLOTS.contains(&element))
}

/// The Custom menu component for one menu slot.
pub struct CustomMenu {
    slot: SlotId,
    cell: MenuListCell,
    glide: GlideCell,
    parts: Vec<Box<dyn Component>>,
}

impl CustomMenu {
    /// The menu of `slot`, drawn from `cell`, its selection gliding on `glide`.
    pub fn new(slot: SlotId, cell: MenuListCell, glide: GlideCell) -> Self {
        Self { slot, cell, glide, parts: Vec::new() }
    }
}

impl Component for CustomMenu {
    fn layout(&mut self, cx: &LayoutCx<'_>, _bounds: Rect) {
        let Some(list) = self.cell.get(self.slot) else {
            self.glide.forget(self.slot);
            self.parts = Vec::new();
            return;
        };
        self.parts = screen(self.slot, &list, cx, &self.glide).finish();
    }

    fn build(&self, out: &mut DrawList) {
        for part in &self.parts {
            part.build(out);
        }
    }
}

/// The parts of the screen `list` on `slot`, its selection plate gliding on `glide` (no glide with motion reduction).
fn screen<'a, 'b>(slot: SlotId, list: &MenuList, cx: &'a LayoutCx<'b>, glide: &GlideCell) -> Parts<'a, 'b> {
    let look = MenuLook::from_skin(cx.skin);
    let step = match list.style {
        MenuStyle::Showroom => showroom::step_of(list),
        MenuStyle::Cards => cards::step_of(list),
        _ => list.selected,
    };
    let pace = glide.pace.of(slot, (&list.title, step), cx.time_s, look.reduce_motion());
    let mut parts = Parts::new(cx, garage::frame_of(list, list.aspect, look.text_size()), pace);
    parts.words = (!look.reduce_motion()).then(|| (glide.clone(), slot));
    let duration = match look.reduce_motion() {
        true => 0.0,
        false => glide::GLIDE_SECS,
    };
    let plate = |target: Option<f32>| target.map(|y| glide.follow(slot, &list.title, y, cx.time_s, duration));
    let settled =
        |bars: [f32; 3]| std::array::from_fn(|i| glide.settle(slot, i, bars[i], cx.time_s, look.reduce_motion()));
    match list.style {
        MenuStyle::Dialog => parts.dialog(list),
        MenuStyle::Credits => parts.credits(list),
        MenuStyle::Event => parts.event(list),
        MenuStyle::Loading => parts.loading(list),
        MenuStyle::Cards => parts.cards(list),
        MenuStyle::Story => parts.story(list),
        MenuStyle::Photo => parts.photo(list),
        MenuStyle::Splash => parts.splash(list),
        MenuStyle::Rival => parts.rival_bio(list),
        MenuStyle::Letter => parts.letter(list),
        MenuStyle::Report => parts.report(list),
        MenuStyle::Showcase => parts.showcase(list),
        MenuStyle::Showroom => parts.showroom(list, settled(showroom::ratings(list))),
        MenuStyle::Shop => {
            parts.garage(list, plate(selected_row(list).map(|row| parts.frame().row_y(row))));
            parts.corner(list, settled(shop::ratings(list)));
        }
        MenuStyle::Inbox => {
            parts.list(list, plate(selected_row(list).map(|row| parts.frame().row_y(row))));
            parts.message_card(list);
        }
        MenuStyle::Tracks => {
            parts.list(list, plate(selected_row(list).map(|row| parts.frame().row_y(row))));
            parts.track(list);
        }
        MenuStyle::RapSheet => {
            parts.list(list, plate(selected_row(list).map(|row| parts.frame().row_y(row))));
            parts.record(list);
        }
        MenuStyle::Palette => {
            parts.swatches(list);
            parts.corner(list, [0.0; 3]);
        }
        MenuStyle::Blacklist => {
            let rows = BlacklistFrame::of(&parts.frame());
            let shown = list.entries.len().min(blacklist::ROWS);
            parts.blacklist(list, plate((list.selected < shown).then(|| rows.row_y(list.selected))));
        }
        MenuStyle::Main | MenuStyle::Sub | MenuStyle::Pause => {
            let plate_y = plate(selected_row(list).map(|row| parts.frame().row_y(row)));
            match ElementId::from_slot(slot) == Some(ElementId::Jukebox) {
                true => parts.jukebox(list, plate_y),
                false => parts.list(list, plate_y),
            }
        }
    }
    parts
}

/// The selected entry's place among the shown ones, or `None` when it is scrolled out of view.
fn selected_row(list: &MenuList) -> Option<usize> {
    let count = list.entries.len();
    let first = layout::first_shown(list.first, count);
    let row = list.selected.checked_sub(first)?;
    (row < layout::shown(count - first)).then_some(row)
}

/// How a string sits on the point it is drawn at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Align {
    /// Its left edge on the point.
    Left,
    /// Its right edge on the point.
    Right,
    /// Its middle on the point.
    Centre,
}

/// The width of the box a string is laid out in. Wide enough for any menu string; the justification places it.
const TEXT_BOX: f32 = 640.0;

/// The parts of one screen, back to front, laid out against one frame.
pub(super) struct Parts<'a, 'b> {
    cx: &'a LayoutCx<'b>,
    frame: MenuFrame,
    pace: Pace,
    /// The clocks of what the page says; none when nothing moves.
    words: Option<(GlideCell, SlotId)>,
    /// The selection's slab where it is now, once it is long enough to be under a row's words.
    slab: Option<Rect>,
    parts: Vec<Box<dyn Component>>,
}

impl<'a, 'b> Parts<'a, 'b> {
    fn new(cx: &'a LayoutCx<'b>, frame: MenuFrame, pace: Pace) -> Self {
        Self { cx, frame, pace, words: None, slab: None, parts: Vec::new() }
    }

    /// How long ago the menu opened and its selection moved.
    pub(super) fn pace(&self) -> Pace {
        self.pace
    }

    /// Whether the slab is under the row at `y`. The words of a row take the slab's own text colour by this and not by the
    /// selection, which is there before the slab.
    pub(super) fn on_slab(&self, y: f32) -> bool {
        self.slab.is_some_and(|slab| (slab.y - y).abs() < slab.h / 2.0)
    }

    /// How long the `part` of the page has said `words`, in seconds. What a page says about the selected entry fades in by
    /// this and not by the selection's own clock: words that stay the same stand still.
    pub(super) fn told(&self, part: &'static str, words: impl std::hash::Hash) -> f32 {
        let Some((glides, slot)) = &self.words else { return Pace::REST.open };
        glides.pace.told(*slot, (part, words), self.cx.time_s)
    }

    /// Whether the player asked for soft flashes.
    fn reduces_flashes(&self) -> bool {
        MenuLook::from_skin(self.cx.skin).reduce_flashes()
    }

    /// The skin colour `key`, its alpha multiplied by `opacity`; clear when the skin lacks it.
    pub(super) fn colour(&self, key: &str, opacity: f32) -> Rgba {
        self.cx.skin.colour(key).map_or([0; 4], |colour| fade(colour, opacity))
    }

    /// Adds `shape`.
    pub(super) fn shape(&mut self, shape: Shape) {
        if !shape.is_empty() {
            self.add(shape);
        }
    }

    /// The frame the parts are placed in.
    pub(super) fn frame(&self) -> MenuFrame {
        self.frame
    }

    /// The layout context the parts are made against.
    pub(super) fn cx(&self) -> &'a LayoutCx<'b> {
        self.cx
    }

    fn finish(self) -> Vec<Box<dyn Component>> {
        self.parts
    }

    /// A string whose `align` side is at `(x, y)`, centred on `y` vertically.
    pub(super) fn text(&mut self, label: Label, (x, y): (f32, f32), align: Align) {
        let height = self.frame.sizing().units(40.0);
        let (centre, flags) = match align {
            Align::Left => (x + TEXT_BOX / 2.0, justify::V_CENTRE),
            Align::Right => (x - TEXT_BOX / 2.0, justify::H_RIGHT | justify::V_CENTRE),
            Align::Centre => (x, justify::H_CENTRE | justify::V_CENTRE),
        };
        let text = label.justify(flags).laid_out(Rect::new(centre, y, TEXT_BOX, height), self.frame.sizing(), self.cx);
        self.parts.push(Box::new(text));
    }

    /// Adds a part that was laid out when it was made.
    pub(super) fn add(&mut self, part: impl Component + 'static) {
        self.parts.push(Box::new(part));
    }
}
