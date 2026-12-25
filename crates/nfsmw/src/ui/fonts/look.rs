//! The Custom look's faces for the game's own screens. A screen the look does not draw itself (the challenge list, a
//! race's briefing, the shops) still shows the game's package, whose text names a bitmap font. Under the Custom style
//! that font is one made here from the look's bundled face ([`system_fonts`]), so every screen speaks in one voice.
//!
//! A made font stands exactly where the stock one stood: it has the stock name, line, baseline and height of capitals,
//! and whole-pixel advances, so the packages' layouts, wrapping and leading hold. Only its picture is finer: it is
//! [`DETAIL`] times the size its glyph coordinates count in, which [`LookFont::size`] tells the layout. A face wider than
//! the stock one is set smaller until it takes no more room.
//!
//! Titles are set in the stencil, all in capitals, like the look's own; the rest in the reading face. A string with
//! letters the face lacks is left to the caller, which draws it in its fallback font.

use std::collections::HashMap;
use std::sync::OnceLock;

use ab_glyph::{Font as _, FontArc, PxScale, ScaleFont};
use blackbox_feng::font::{Font, Glyph};

use crate::ui::assets::Image;
use crate::ui::system_fonts::{self, Role};

/// How much finer the picture is than the pixels its glyphs are measured in.
const DETAIL: u32 = 4;
/// The picture's width in those pixels, and the gap round a glyph.
const WIDTH: u32 = 512;
const GAP: u32 = 2;
/// What the made textures' names start with, so they are never taken for the stock ones.
const PREFIX: &str = "LOOK_";
/// The letters a face's width is judged by: about as often as running text has them.
const SAMPLE: &str = "eeeettaaooiinnsshhrrdlucmfgypbvk ETAOINSRC 0123";
/// The punctuation past Latin Extended-A that the game's strings use.
const MARKS: &str = "\u{2013}\u{2014}\u{2018}\u{2019}\u{201C}\u{201D}\u{201E}\u{2022}\u{2026}\u{20AC}\u{2122}";

/// One made font and its picture.
pub struct LookFont {
    pub font: Font,
    picture: Image,
}

impl LookFont {
    /// The size its glyph coordinates are divided by.
    pub fn size(&self) -> (u32, u32) {
        (self.picture.width / DETAIL, self.picture.height / DETAIL)
    }

    pub fn picture(&self) -> &Image {
        &self.picture
    }
}

/// The made fonts by the stock font's name hash, each made the first time it is asked for.
#[derive(Default)]
pub struct LookFonts {
    made: HashMap<u32, OnceLock<Option<LookFont>>>,
}

impl LookFonts {
    /// Room for a made font for each of `stock`, name hashes.
    pub fn new(stock: impl IntoIterator<Item = u32>) -> Self {
        Self { made: stock.into_iter().map(|hash| (hash, OnceLock::new())).collect() }
    }

    /// The made font that stands in for `stock`; `None` when the look's faces cannot (they did not load).
    pub fn get(&self, stock: &Font) -> Option<&LookFont> {
        self.made.get(&stock.hash)?.get_or_init(|| make(stock)).as_ref()
    }

    /// The made font whose picture has the texture key `texture`.
    pub fn by_texture(&self, texture: u32) -> Option<&LookFont> {
        self.made.values().filter_map(|made| made.get()?.as_ref()).find(|made| made.font.texture_hash == texture)
    }
}

/// How the face is set to stand in for a stock font, in stock pixels.
#[derive(Clone, Copy)]
struct Setting {
    face: &'static FontArc,
    /// The face's size, its baseline from the line's top, and the advance every digit takes.
    size: PxScale,
    baseline: f32,
    digit: f32,
    /// Small letters are drawn as capitals.
    capitals: bool,
}

/// A glyph measured: its table entry, still without a place in the picture, and the character drawn for it.
struct Cell {
    glyph: Glyph,
    drawn: char,
    /// Where the pen is in the glyph's box, stock pixels.
    pen: f32,
}

/// The stand-in for `stock`.
fn make(stock: &Font) -> Option<LookFont> {
    let setting = setting(stock)?;
    let mut cells: Vec<Cell> = repertoire().filter_map(|ch| cell(&setting, ch)).collect();
    cells.sort_by_key(|cell| cell.glyph.unicode);
    let height = pack(&mut cells);
    let mut picture = Image {
        width: WIDTH * DETAIL,
        height: height * DETAIL,
        rgba: [255, 255, 255, 0].repeat((WIDTH * height * DETAIL * DETAIL) as usize),
        blend: 1,
    };
    for cell in &cells {
        paint(&mut picture, &setting, cell);
    }
    let glyphs = cells.into_iter().map(|cell| cell.glyph).collect();
    let texture = format!("{PREFIX}{}", stock.name);
    Some(LookFont { font: Font::from_glyphs(&stock.name, &texture, (stock.ascent, stock.descent), glyphs), picture })
}

/// The characters a made font has.
fn repertoire() -> impl Iterator<Item = char> {
    (' '..='~').chain('\u{A0}'..='\u{17F}').chain(MARKS.chars())
}

/// How the look's face stands in for `stock`: its capitals as high and on the same line, unless that would take more room.
fn setting(stock: &Font) -> Option<Setting> {
    let title = stock.name.to_ascii_lowercase().contains("title");
    let role = match title {
        true => Role::DisplayNumeric,
        false => Role::Numeric,
    };
    let face = system_fonts::font(role, "")?;
    let capital = stock.glyph(u16::from(b'H'))?;
    let caps = f32::from(capital.height);
    let foot = f32::from(capital.offset_y) + caps;
    // Measured at a round size first.
    let trial = PxScale::from(100.0);
    let trial_caps = face.outline_glyph(face.glyph_id('H').with_scale(trial))?.px_bounds().height();
    let by_height = 100.0 * caps / trial_caps;
    let advance = |ch: char| face.as_scaled(trial).h_advance(face.glyph_id(shown(ch, title)));
    let ours: f32 = SAMPLE.chars().map(advance).sum::<f32>() / 100.0;
    let theirs: f32 = SAMPLE
        .chars()
        .filter_map(|ch| stock.glyph(u16::try_from(u32::from(ch)).ok()?))
        .map(|glyph| f32::from(glyph.advance_x))
        .sum();
    let size = match theirs > 0.0 {
        true => by_height.min(theirs / ours),
        false => by_height,
    };
    // Smaller capitals stay in the middle of where the stock ones stood.
    let baseline = foot - (caps - caps * size / by_height) / 2.0;
    let digit = advance('0') * size / 100.0;
    Some(Setting { face, size: PxScale::from(size), baseline, digit, capitals: title })
}

/// The character drawn for `ch`: its capital where small letters are drawn as capitals and it has just one.
fn shown(ch: char, capitals: bool) -> char {
    let mut upper = ch.to_uppercase();
    match (capitals, upper.next(), upper.next()) {
        (true, Some(one), None) => one,
        _ => ch,
    }
}

/// The table entry of `ch`, or `None` when the face has no such letter.
fn cell(setting: &Setting, ch: char) -> Option<Cell> {
    let unicode = u16::try_from(u32::from(ch)).ok()?;
    let drawn = shown(ch, setting.capitals);
    let id = setting.face.glyph_id(drawn);
    if id.0 == 0 {
        return None;
    }
    let own = setting.face.as_scaled(setting.size).h_advance(id);
    let advance = match drawn.is_ascii_digit() {
        true => setting.digit,
        false => own,
    };
    let advance = advance.round().max(1.0);
    let mut glyph = Glyph {
        unicode,
        width: 1,
        height: 1,
        u: 0,
        v: 0,
        advance_y: 0,
        offset_x: 0,
        offset_y: 0,
        kern_count: 0,
        kern_index: 0,
        advance_x: advance as i16,
    };
    let Some(outline) = setting.face.outline_glyph(id.with_scale(setting.size)) else {
        return Some(Cell { glyph, drawn, pen: 0.0 });
    };
    // The rounding of the advance is shared by both sides of the letter.
    let shift = (advance - own) / 2.0;
    let bounds = outline.px_bounds();
    let (left, right) = ((bounds.min.x + shift).floor(), (bounds.max.x + shift).ceil());
    let (top, bottom) = ((bounds.min.y + setting.baseline).floor(), (bounds.max.y + setting.baseline).ceil());
    glyph.width = (right - left).max(4.0) as u8;
    glyph.height = (bottom - top) as u8;
    glyph.offset_x = left as i8;
    glyph.offset_y = top as i8;
    Some(Cell { glyph, drawn, pen: shift - left })
}

/// Gives every cell its place, in rows, and returns the picture's height in stock pixels.
fn pack(cells: &mut [Cell]) -> u32 {
    let (mut x, mut y, mut row) = (GAP, GAP, 0);
    for Cell { glyph, .. } in cells {
        let (width, height) = (u32::from(glyph.width) + 1, u32::from(glyph.height));
        if x + width + GAP > WIDTH {
            (x, y, row) = (GAP, y + row + GAP, 0);
        }
        (glyph.u, glyph.v) = (x as u16, y as u16);
        x += width + GAP;
        row = row.max(height);
    }
    y + row + GAP
}

/// Draws a cell's letter into the picture. The layout takes a pixel more of the picture than the glyph's box is wide, so
/// the letter is drawn that much wider.
fn paint(picture: &mut Image, setting: &Setting, cell: &Cell) {
    let glyph = &cell.glyph;
    let detail = DETAIL as f32;
    let spread = (f32::from(glyph.width) + 1.0) / f32::from(glyph.width);
    let scale = PxScale { x: setting.size.x * detail * spread, y: setting.size.y * detail };
    let pen = ab_glyph::point(
        (f32::from(glyph.u) + cell.pen * spread) * detail,
        (f32::from(glyph.v) + setting.baseline - f32::from(glyph.offset_y)) * detail,
    );
    let sized = setting.face.glyph_id(cell.drawn).with_scale_and_position(scale, pen);
    let Some(outline) = setting.face.outline_glyph(sized) else { return };
    let (left, top) = (outline.px_bounds().min.x as i64, outline.px_bounds().min.y as i64);
    let (width, height) = (i64::from(picture.width), i64::from(picture.height));
    outline.draw(|x, y, cover| {
        let (x, y) = (left + i64::from(x), top + i64::from(y));
        if !(0..width).contains(&x) || !(0..height).contains(&y) {
            return;
        }
        let at = (4 * (y * width + x) + 3) as usize;
        picture.rgba[at] = picture.rgba[at].max((cover.clamp(0.0, 1.0) * 255.0).round() as u8);
    });
}

#[cfg(test)]
#[path = "look_tests.rs"]
mod tests;
