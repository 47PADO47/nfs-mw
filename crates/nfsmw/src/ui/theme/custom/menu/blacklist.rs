//! The Blacklist (`Blacklist`, `MenuStyle::Blacklist`): the shade, the title and the count of rivals beaten, the fifteen
//! rivals as slats (rank, picture, name, bounty and where the player stands with them), the selected one on the accent
//! slab, and the selected rival's card at the right when the window has room for it (`rival.rs`). The rows' geometry is
//! shared with the frontend's hit test ([`row_at`]).

use blackbox_ui::{Component, Image, Rect, Skin};
use glam::Vec2;

use super::layout::MenuFrame;
use super::list::DISABLED;
use super::{Align, Parts};
use crate::i18n::t;
use crate::ui::theme::custom::shape::Shape;
use crate::ui::theme::custom::text::Label;
use crate::ui::theme::custom::tokens::{fade, keys};
use crate::ui::theme::{MenuEntry, MenuList, MenuValue, RivalInfo, RivalStatus};

/// How many rivals the list holds.
pub const ROWS: usize = 15;
/// The alpha of the slat under a row.
const SLAT: f32 = 0.50;
/// The title's middle and the first row's top below the safe area's top, and the room kept above the footer line, at
/// scale 1.
const TITLE_Y: f32 = 26.0;
const TOP: f32 = 58.0;
const FOOTER_GAP: f32 = 20.0;
/// A row's pitch at text size 1, the gap between two rows' plates, and a row's width, at scale 1.
const ROW_PITCH: f32 = 24.0;
const ROW_GAP: f32 = 2.0;
const ROW_WIDTH: f32 = 470.0;
/// The text sizes: the count of rivals beaten, a rank, a name, a bounty and a status.
const COUNT_SIZE: f32 = 26.0;
const RANK_SIZE: f32 = 19.0;
const NAME_SIZE: f32 = 17.0;
const TEXT_SIZE: f32 = 14.0;
const STATUS_SIZE: f32 = 10.5;
/// How far a row travels as it comes in.
const TRAVEL: f32 = 46.0;
/// The columns, from the row's left edge at scale 1: the rank's right edge, the picture's left and side, the name's
/// left and room, the bounty's right edge, and the status's inset from the row's right.
const RANK_RIGHT: f32 = 38.0;
const PICTURE_LEFT: f32 = 48.0;
const PICTURE: f32 = 22.0;
const NAME_LEFT: f32 = 80.0;
const NAME_ROOM: f32 = 180.0;
const BOUNTY_RIGHT: f32 = 354.0;
const STATUS_INSET: f32 = 14.0;
/// The card's gap from the rows and the least width it needs, at scale 1.
const CARD_GAP: f32 = 24.0;
const CARD_LEAST: f32 = 140.0;
/// The share of the secondary text colour's brightness a picture of a rival not reached yet keeps.
const LOCKED_SHARE: f32 = 0.4;

/// The tint of a rival's picture: none when the rival is reached, else the skin's secondary text colour dimmed, so a
/// theme's own neutrals decide how dark the locked pictures are.
pub(super) fn picture_tint(skin: &Skin, locked: bool) -> [u8; 4] {
    let untinted = [u8::MAX; 4];
    let Some([r, g, b, _]) = skin.colour(keys::TEXT_SECONDARY).filter(|_| locked) else { return untinted };
    let dim = |channel: u8| (f32::from(channel) * LOCKED_SHARE).round() as u8;
    [dim(r), dim(g), dim(b), u8::MAX]
}

/// Where the Blacklist's parts are, in one menu frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BlacklistFrame {
    left: f32,
    width: f32,
    top: f32,
    bottom: f32,
    pitch: f32,
    title_y: f32,
    scale: f32,
    card: Option<Rect>,
}

impl BlacklistFrame {
    /// The Blacklist's places in `frame`.
    pub fn of(frame: &MenuFrame) -> Self {
        let s = frame.scale();
        let safe = frame.safe();
        let top = safe.min_y() + TOP * s;
        let bottom = frame.footer_y() - FOOTER_GAP * s;
        let pitch = frame.sizing().units(ROW_PITCH).min((bottom - top) / ROWS as f32);
        let left = frame.plate_left();
        let width = (ROW_WIDTH * s).min(safe.max_x() - left);
        let card_left = left + width + CARD_GAP * s;
        let card_width = safe.max_x() - card_left;
        let card = (card_width >= CARD_LEAST * s)
            .then(|| Rect::new(card_left + card_width / 2.0, (top + bottom) / 2.0, card_width, bottom - top));
        Self { left, width, top, bottom, pitch, title_y: safe.min_y() + TITLE_Y * s, scale: s, card }
    }

    /// The y of the middle of the `i`th row.
    pub fn row_y(&self, i: usize) -> f32 {
        self.top + self.pitch * (i as f32 + 0.5)
    }

    /// The plate of the row whose middle is at `y`.
    pub fn row_rect(&self, y: f32) -> Rect {
        Rect::new(self.left + self.width / 2.0, y, self.width, self.pitch - ROW_GAP * self.scale)
    }

    /// The left and right edges of the rows.
    pub fn left(&self) -> f32 {
        self.left
    }

    pub fn right(&self) -> f32 {
        self.left + self.width
    }

    /// The top of the first row and the lowest the last may reach (the bio page uses the same band).
    pub fn top(&self) -> f32 {
        self.top
    }

    pub fn bottom(&self) -> f32 {
        self.bottom
    }

    /// The y of the title's middle.
    pub fn title_y(&self) -> f32 {
        self.title_y
    }

    /// The selected rival's card at the right of the rows, or `None` when the window is too narrow for it.
    pub fn card(&self) -> Option<Rect> {
        self.card
    }
}

/// The row of a Blacklist under a point of the screen, on a window `aspect` wide at `text_size`. The whole band of a
/// row answers, from the window's left edge to the end of its plate.
pub fn row_at(point: Vec2, list: &MenuList, aspect: f32, text_size: f32) -> Option<usize> {
    let rows = BlacklistFrame::of(&MenuFrame::new(aspect, text_size));
    if point.x > rows.right() {
        return None;
    }
    let shown = list.entries.len().min(ROWS);
    (0..shown).find(|&i| (point.y - rows.row_y(i)).abs() <= rows.pitch / 2.0)
}

/// The `i`th entry of a list with the rival it holds.
pub(super) fn rival_at(list: &MenuList, i: usize) -> Option<(&MenuEntry, &RivalInfo)> {
    let entry = list.entries.get(i)?;
    match &entry.value {
        MenuValue::Rival(info) => Some((entry, info)),
        _ => None,
    }
}

/// The colour key and alpha of a status: success for a rival beaten, the accent for the one in hand, faint for the rest.
pub(super) fn status_look(status: RivalStatus) -> (&'static str, f32) {
    match status {
        RivalStatus::Complete => (keys::SUCCESS, 1.0),
        RivalStatus::InProgress => (keys::ACCENT, 1.0),
        RivalStatus::Locked => (keys::TEXT_SECONDARY, DISABLED),
    }
}

/// A status as the screen writes it.
pub(super) fn status_text(status: RivalStatus) -> String {
    match status {
        RivalStatus::Complete => t!("race-rival-complete"),
        RivalStatus::InProgress => t!("race-rival-in-progress"),
        RivalStatus::Locked => t!("race-rival-locked"),
    }
}

impl Parts<'_, '_> {
    /// The Blacklist: the shade, the title and count, a slat per rival with the selection slab at `plate_y`, the
    /// selected rival's card and the footer.
    pub(super) fn blacklist(&mut self, list: &MenuList, plate_y: Option<f32>) {
        let frame = self.frame();
        let rows = BlacklistFrame::of(&frame);
        self.backdrop(list.style, rows.right(), true);
        self.heading(&list.title, rows.title_y());
        if !list.message.is_empty() {
            let count = Label::stencil(list.message.clone(), COUNT_SIZE).colour(keys::ACCENT);
            self.text(count, (rows.right(), rows.title_y() + rows.scale * 4.0), Align::Right);
        }
        let shown = list.entries.len().min(ROWS);
        let ink = self.colour(keys::INK, SLAT);
        let slats = (0..shown).fold(Shape::new(), |slats, i| {
            let come = self.arrived(i);
            slats.shaded(rows.row_rect(rows.row_y(i)), [fade(ink, come), fade(ink, 0.6 * come)])
        });
        self.shape(slats);
        if let Some(row) = self.pace().left.filter(|row| *row < shown) {
            self.afterglow(rows.row_rect(rows.row_y(row)));
        }
        if let Some(y) = plate_y {
            self.selection(rows.row_rect(y));
        }
        for (i, entry) in list.entries.iter().take(ROWS).enumerate() {
            self.rival_row(entry, (i, i == list.selected), &rows);
        }
        if let (Some(area), Some((entry, info))) = (rows.card(), rival_at(list, list.selected)) {
            self.rival_card(&entry.label, info, area);
        }
        self.footer(&list.hints);
    }

    /// One rival's row: rank, picture, name, bounty and status.
    fn rival_row(&mut self, entry: &MenuEntry, (i, selected): (usize, bool), rows: &BlacklistFrame) {
        let MenuValue::Rival(info) = &entry.value else { return };
        let s = rows.scale;
        let y = rows.row_y(i);
        let come = self.arrived(i);
        let left = rows.left() - TRAVEL * s * (1.0 - come);
        let locked = info.status == RivalStatus::Locked;
        let (colour, alpha) = match (selected, locked) {
            (true, _) => (keys::ON_ACCENT, 1.0),
            (false, true) => (keys::TEXT, DISABLED),
            (false, false) => (keys::TEXT, 0.92),
        };
        let alpha = alpha * come;
        let rank = Label::stencil(info.rank.to_string(), RANK_SIZE).colour(colour).opacity(alpha);
        self.text(rank, (left + RANK_RIGHT * s, y), Align::Right);
        if info.portrait != 0 {
            let tint = fade(picture_tint(self.cx().skin, locked && !selected), come);
            let side = (PICTURE * s).min(rows.pitch);
            let rect = Rect::new(left + (PICTURE_LEFT + PICTURE / 2.0) * s, y, side, side);
            let mut picture = Image::raw(info.portrait).with_tint(tint);
            picture.layout(self.cx(), rect);
            self.add(picture);
        }
        let sizing = self.frame().sizing();
        let name = Label::display(entry.label.to_uppercase(), NAME_SIZE).fitted(NAME_ROOM * s, sizing);
        self.text(name.colour(colour).opacity(alpha), (left + NAME_LEFT * s, y), Align::Left);
        let bounty = Label::numeric(info.bounty.clone(), TEXT_SIZE).colour(colour).opacity(alpha);
        self.text(bounty, (left + BOUNTY_RIGHT * s, y), Align::Right);
        let (status_colour, status_alpha) = match selected {
            true => (keys::ON_ACCENT, 1.0),
            false => status_look(info.status),
        };
        let status = Label::heading(status_text(info.status).to_uppercase(), STATUS_SIZE)
            .colour(status_colour)
            .opacity(status_alpha * come);
        self.text(status, (rows.right() - STATUS_INSET * s, y), Align::Right);
    }
}
