//! Text in the Custom look's font roles (`docs/specs/custom-hud/typography.md`). One rule sets the type: what is glanced at
//! is stencilled (the speed, the place, a page's title, a short call), what is read is not (names, rows, sentences), and
//! all of it stands upright. The lean belongs to the shapes. A [`Label`] names its role, its size in HUD units at scale 1 and a
//! token colour; [`Label::laid_out`] turns it into a `blackbox_ui::Text` sized by the HUD scale and `[custom_hud]
//! text_size`, with its colour faded by the opacity.
//!
//! Numbers keep a stable width because the numeric role's font key (`CUSTOM_NUMERIC_FONT_KEY`) is drawn with tabular
//! digits by the raster text (`ui/raster_text.rs`), whatever the face.

use blackbox_ui::{Component, DEFAULT_Z, LayoutCx, Rect, Text};

use super::layout::HudBox;
use super::tokens::{faded_skin, keys};
use crate::settings::hud::HudSettings;
use crate::ui::raster_text::{
    CUSTOM_DISPLAY_FONT_KEY, CUSTOM_DISPLAY_NUMERIC_FONT_KEY, CUSTOM_LABEL_FONT_KEY, CUSTOM_LABEL_WIDE_FONT_KEY,
    CUSTOM_NUMERIC_FONT_KEY, UNITS_PER_SCALE, width_units,
};

/// The sizes of the type hierarchy at scale 1, in HUD units (the height of the text).
pub mod size {
    pub const SPEED: f32 = 37.0;
    /// The speed unit and short headings (`POS`, `LAP`, `HEAT`).
    pub const HEADING: f32 = 10.0;
    pub const NOTIFICATION_TITLE: f32 = 14.0;
    /// A notification's second line, a chip's text.
    pub const NOTIFICATION_LINE: f32 = 11.0;
    /// An entry of a menu of places to go, an entry of a settings page, a section's name and a page's title.
    pub const MENU_ROW: f32 = 22.0;
    pub const SETTING_ROW: f32 = 16.0;
    pub const SECTION: f32 = 12.0;
    pub const MENU_TITLE: f32 = 46.0;
}

/// The font roles.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    /// Condensed, semi-bold, tabular digits: speed, gear, places, counts, timers, distances, gaps.
    Numeric,
    /// Neutral regular: notification text, secondary labels, menu rows.
    Label,
    /// Semi-condensed, semi-bold, spaced: short uppercase headings.
    LabelWide,
    /// Heavy: menu entries, names, the headline of a notice.
    Display,
    /// The stencil, with tabular digits: the speed, the place, titles and calls of a word or three.
    DisplayNumeric,
}

impl Role {
    /// The raster font key of the role, which its strings are measured in.
    fn raster_key(self) -> u32 {
        match self {
            Role::Numeric => CUSTOM_NUMERIC_FONT_KEY,
            Role::Label => CUSTOM_LABEL_FONT_KEY,
            Role::LabelWide => CUSTOM_LABEL_WIDE_FONT_KEY,
            Role::Display => CUSTOM_DISPLAY_FONT_KEY,
            Role::DisplayNumeric => CUSTOM_DISPLAY_NUMERIC_FONT_KEY,
        }
    }

    /// The width of `text` in the role, `size` units high at scale 1, in canvas units at `sizing`. An estimate when the
    /// font did not load.
    pub fn width(self, text: &str, size: f32, sizing: Sizing) -> f32 {
        let estimate = text.chars().count() as f32 * 0.45 * sizing.units(size);
        width_units(self.raster_key(), text, sizing.glyph_scale(size)).unwrap_or(estimate)
    }

    /// `size`, or less when `text` at that size is wider than `room` canvas units.
    pub fn fitted(self, text: &str, size: f32, room: f32, sizing: Sizing) -> f32 {
        let width = self.width(text, size, sizing);
        match width > room && width > 0.0 {
            true => size * (room / width).max(0.0),
            false => size,
        }
    }

    /// The skin font key of the role (`custom.font.*`).
    pub fn font_key(self) -> &'static str {
        match self {
            Role::Numeric => keys::FONT_NUMERIC,
            Role::Label => keys::FONT_LABEL,
            Role::LabelWide => keys::FONT_LABEL_WIDE,
            Role::Display => keys::FONT_DISPLAY,
            Role::DisplayNumeric => keys::FONT_DISPLAY_NUMERIC,
        }
    }
}

/// How large the HUD's text is: the effective HUD scale (`HudBox::scale`) and `[custom_hud] text_size`, which scales
/// text only, on top of the scale.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sizing {
    pub scale: f32,
    pub text_size: f32,
}

impl Sizing {
    pub fn new(scale: f32, text_size: f32) -> Self {
        Self { scale, text_size }
    }

    /// The sizing of `frame`'s scale and `settings`' text size.
    pub fn of(frame: &HudBox, settings: &HudSettings) -> Self {
        Self::new(frame.scale(), settings.text_size)
    }

    /// The drawn height of text `size` units high at scale 1, in canvas units.
    pub fn units(self, size: f32) -> f32 {
        size * self.scale * self.text_size
    }

    /// The `Text` glyph scale that draws text `size` units high at scale 1: the raster text is `UNITS_PER_SCALE` units
    /// high at glyph scale 1.
    pub fn glyph_scale(self, size: f32) -> f32 {
        self.units(size) / UNITS_PER_SCALE
    }
}

impl Default for Sizing {
    fn default() -> Self {
        Self::new(1.0, 1.0)
    }
}

/// A string to draw in one role, size and token colour.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    role: Role,
    text: String,
    size: f32,
    colour: &'static str,
    justification: u32,
    opacity: f32,
    z: f32,
}

impl Label {
    /// `text` in `role`, `size` units high at scale 1, in the primary text colour.
    pub fn new(role: Role, text: impl Into<String>, size: f32) -> Self {
        Self { role, text: text.into(), size, colour: keys::TEXT, justification: 0, opacity: 1.0, z: DEFAULT_Z }
    }

    /// A number in the condensed numeric face (tabular digits), in the primary text colour.
    pub fn numeric(text: impl Into<String>, size: f32) -> Self {
        Self::new(Role::Numeric, text, size)
    }

    /// A label in the neutral face, in the primary text colour.
    #[allow(clippy::self_named_constructors)] // `Label::label` reads as the role it builds, beside `numeric` and `heading`
    pub fn label(text: impl Into<String>, size: f32) -> Self {
        Self::new(Role::Label, text, size)
    }

    /// A short heading in the spaced face, in the secondary text colour.
    pub fn heading(text: impl Into<String>, size: f32) -> Self {
        Self::new(Role::LabelWide, text, size).colour(keys::TEXT_SECONDARY)
    }

    /// A menu entry, a name or a headline in the heavy face, in the primary text colour.
    pub fn display(text: impl Into<String>, size: f32) -> Self {
        Self::new(Role::Display, text, size)
    }

    /// A big number or a short call in the stencil (tabular digits), in the primary text colour.
    pub fn stencil(text: impl Into<String>, size: f32) -> Self {
        Self::new(Role::DisplayNumeric, text, size)
    }

    /// The label at a smaller size when it would be wider than `room` canvas units at `sizing`.
    pub fn fitted(self, room: f32, sizing: Sizing) -> Self {
        let size = self.role.fitted(&self.text, self.size, room, sizing);
        Self { size, ..self }
    }

    /// Its size, in units at scale 1: smaller than asked for after [`Label::fitted`] when there was no room.
    pub fn size(&self) -> f32 {
        self.size
    }

    /// How wide the label is, in canvas units at `sizing`.
    pub fn width(&self, sizing: Sizing) -> f32 {
        self.role.width(&self.text, self.size, sizing)
    }

    /// Draws in the skin colour `key` (a `custom.*` key) instead.
    pub fn colour(self, key: &'static str) -> Self {
        Self { colour: key, ..self }
    }

    /// Sets the justification flags (`blackbox_ui::justify`).
    pub fn justify(self, flags: u32) -> Self {
        Self { justification: flags, ..self }
    }

    /// Multiplies the colour's alpha by `opacity`: `[custom_hud] opacity` times the element's own fade.
    pub fn opacity(self, opacity: f32) -> Self {
        Self { opacity, ..self }
    }

    /// Multiplies the opacity the label has by `share`.
    pub fn faded(self, share: f32) -> Self {
        Self { opacity: self.opacity * share, ..self }
    }

    /// Sets the depth. A lower `z` draws on top.
    pub fn z(self, z: f32) -> Self {
        Self { z, ..self }
    }

    /// The `Text` that draws this label in `rect` (canvas units) at `sizing`, laid out against `cx`'s skin with the
    /// colour faded. The returned text is already laid out: build it, and do not lay it out again with an unfaded skin.
    pub fn laid_out(&self, rect: Rect, sizing: Sizing, cx: &LayoutCx<'_>) -> Text {
        let font = self.role.font_key();
        let skin = faded_skin(cx.skin, &[self.colour], &[font], self.opacity);
        let mut text = Text::new(font, self.text.clone())
            .with_colour_key(self.colour)
            .with_scale(sizing.glyph_scale(self.size))
            .with_justification(self.justification)
            .with_z(self.z);
        text.layout(&LayoutCx::new(&skin, cx.time_s), rect);
        text
    }
}
