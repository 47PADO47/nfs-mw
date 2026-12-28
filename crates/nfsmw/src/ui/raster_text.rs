//! Text drawn in a TrueType font: the one the egui overlay (the FPS counter) draws in. The game's own text is bitmap FEng
//! fonts, which blur when scaled up, so the Remastered theme names this font key on its text instead. The presenter
//! rasterises the string once and draws it as a texture (`ui/present/blackbox.rs`).
//!
//! The Custom look's own keys draw in its bundled faces, or the system's for letters those lack (`ui/system_fonts`), and in
//! the egui font, narrowed, where neither serves (`docs/specs/custom-hud-fonts.md`). Their line is set by the capitals
//! ([`LINE_OF_CAPS`]), so one size reads the same in every font and capitals stand in the middle of their row.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock, PoisonError};

use ab_glyph::{Font, FontArc, PxScale, ScaleFont};

use super::assets::Image;
use super::system_fonts::{self, Role};

/// The skin font key the Remastered theme gives its text. Not a FEng font hash: the presenter checks for it first.
pub const RASTER_FONT_KEY: u32 = 0x5241_5354;
/// The Remastered theme's numbers: the same font, drawn heavier than its text.
pub const RASTER_NUMBER_FONT_KEY: u32 = 0x5241_5356;
/// The same font, drawn upright. The Custom theme gives its text this key, so it is not leaned like the Remastered text.
pub const RASTER_UPRIGHT_FONT_KEY: u32 = 0x5241_5355;
/// The monospace font the egui overlay (the FPS counter) draws in, upright. The Remastered map legend uses it so its
/// text matches that overlay instead of the game's leaned font.
pub const RASTER_MONO_FONT_KEY: u32 = 0x5241_5357;
/// The Remastered menus' text: upright, a little spaced. The entries of the vertical menus and their footer hints.
pub const RASTER_MENU_FONT_KEY: u32 = 0x5241_5358;
/// The same face spaced wide. The menus' title and tagline.
pub const RASTER_MENU_WIDE_FONT_KEY: u32 = 0x5241_5359;
/// The menus' title: the wide face, bold.
pub const RASTER_MENU_TITLE_FONT_KEY: u32 = 0x5241_535A;
/// The pursuit timer's digits: upright and semi-bold.
pub const RASTER_TIMER_FONT_KEY: u32 = 0x5241_535B;
/// The Custom HUD's numbers: the system's condensed face, with tabular digits.
pub const CUSTOM_NUMERIC_FONT_KEY: u32 = 0x5241_535C;
/// The Custom HUD's labels: the system's neutral face.
pub const CUSTOM_LABEL_FONT_KEY: u32 = 0x5241_535D;
/// The Custom HUD's spaced captions: the system's neutral face at its full width.
pub const CUSTOM_LABEL_WIDE_FONT_KEY: u32 = 0x5241_535E;
/// The Custom look's heavy face. Menu entries, names and headlines.
pub const CUSTOM_DISPLAY_FONT_KEY: u32 = 0x5241_535F;
/// The stencil with tabular digits: the speed, the place, titles and short calls.
pub const CUSTOM_DISPLAY_NUMERIC_FONT_KEY: u32 = 0x5241_5360;
/// A canvas unit is 2 pixels across and 1.5 down: a string's width in units is its height in units times the aspect times
/// this (`ui/present/blackbox`).
pub const UNITS_ASPECT: f32 = 1.5 / 2.0;
/// Canvas units of text height per unit of text scale.
pub const UNITS_PER_SCALE: f32 = 10.0;

/// The pixel height a string is rasterised at. It is downscaled to the size it is drawn at, so it stays sharp.
const RASTER_HEIGHT_PX: f32 = 128.0;
/// How a string is drawn: its width is stretched by `widen`, and its coverage is raised to `weight`. A weight below 1
/// makes the strokes heavier; 1 keeps them as the font draws them. `tracking` adds space after each glyph, as a fraction
/// of the font's height (before the stretch). `bold` thickens every stroke by that many pixels of the glyph image, which is
/// `RASTER_HEIGHT_PX` tall.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look {
    pub widen: f32,
    pub weight: f32,
    pub tracking: f32,
    pub bold: u32,
}

/// The font as it is drawn: no stretch, no added weight. The Custom theme's text.
pub const PLAIN: Look = Look { widen: 1.0, weight: 1.0, tracking: 0.0, bold: 0 };
/// The Remastered theme's text: wider and heavier than the font's own proportions.
pub const REMASTERED: Look = Look { widen: 1.5, weight: 0.6, tracking: 0.08, bold: 0 };
/// The Remastered theme's numbers: as wide as its text, and heavier still.
pub const NUMBERS: Look = Look { widen: 1.3, weight: 0.4, tracking: 0.0, bold: 0 };
/// The Remastered menus' text: heavier than the font's own strokes, a little spaced.
pub const MENU: Look = Look { widen: 1.23, weight: 0.28, tracking: 0.05, bold: 0 };
/// The Remastered menus' title and tagline: the menu face spaced wide.
pub const MENU_WIDE: Look = Look { widen: 1.14, weight: 0.4, tracking: 0.3, bold: 0 };

/// The pursuit timer's digits: upright, a little wider than the font's own and a little bold.
pub const TIMER: Look = Look { widen: 1.2, weight: 0.45, tracking: 0.02, bold: 2 };

/// The menus' title: spaced, and bold.
pub const MENU_TITLE: Look = Look { widen: 1.14, weight: 0.4, tracking: 0.2, bold: 4 };

/// The stretch that undoes [`UNITS_ASPECT`], so a system font is drawn in the proportions its designer gave it.
const NATURAL: f32 = 1.0 / UNITS_ASPECT;
/// How much taller a Custom line is than its capitals.
const LINE_OF_CAPS: f32 = 1.66;
/// The Custom look's numbers, labels and display text: the fonts' own proportions, small text a hair heavier.
pub const CUSTOM_NUMERIC: Look = Look { widen: NATURAL, ..PLAIN };
pub const CUSTOM_LABEL: Look = Look { weight: 0.9, tracking: 0.006, ..CUSTOM_NUMERIC };
/// Its captions: spaced.
pub const CUSTOM_LABEL_WIDE: Look = Look { weight: 0.9, tracking: 0.035, ..CUSTOM_NUMERIC };
pub const CUSTOM_DISPLAY: Look = Look { tracking: 0.008, ..CUSTOM_NUMERIC };
/// Its big numbers.
pub const CUSTOM_DISPLAY_NUMERIC: Look = CUSTOM_NUMERIC;
/// The Custom HUD's numbers in the bundled font, when the system has none: narrowed to imitate a condensed face, and
/// heavier, since the bundled face is a light weight.
pub const CONDENSED_NUMERIC: Look = Look { widen: 0.82, weight: 0.5, tracking: 0.0, bold: 0 };
/// The Custom HUD's labels in the bundled font: a little narrowed and heavier.
pub const CONDENSED_LABEL: Look = Look { widen: 0.88, weight: 0.75, tracking: 0.0, bold: 0 };
/// The Custom display face in the bundled font: narrowed, and as heavy as the light face goes.
pub const CONDENSED_DISPLAY: Look = Look { widen: 0.9, weight: 0.4, tracking: 0.0, bold: 3 };
/// The Custom HUD's captions in the bundled font: nearly its own width, a little heavier, spaced.
pub const CONDENSED_LABEL_WIDE: Look = Look { widen: 0.95, weight: 0.8, tracking: 0.06, bold: 0 };

/// The font a face draws in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The egui proportional font.
    Egui,
    /// The egui monospace font, the one the FPS overlay draws in.
    EguiMono,
    /// The Custom look's font for the role, or the egui proportional font when none has the letters.
    System(Role),
}

/// How a font key is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Face {
    pub look: Look,
    pub source: Source,
    /// Drawn upright; the Remastered cluster's text leans.
    pub upright: bool,
}

impl Face {
    /// Every digit takes the advance of the `0`, so a number does not shift as its digits change. The Custom numbers.
    pub fn tabular(&self) -> bool {
        matches!(self.source, Source::System(Role::Numeric | Role::DisplayNumeric))
    }

    /// Whether the face is rasterised at the size it is drawn at, rather than once and scaled: the Custom faces, whose
    /// small text would lose its edges to the scaling.
    pub fn sized(&self) -> bool {
        matches!(self.source, Source::System(_))
    }
}

/// The face a skin font key names, or `None` for a key that is not rasterised text (a FEng font hash).
pub fn face(key: u32) -> Option<Face> {
    let (look, source, upright) = match key {
        RASTER_FONT_KEY => (REMASTERED, Source::Egui, false),
        RASTER_NUMBER_FONT_KEY => (NUMBERS, Source::Egui, false),
        RASTER_UPRIGHT_FONT_KEY => (PLAIN, Source::Egui, true),
        RASTER_MONO_FONT_KEY => (PLAIN, Source::EguiMono, true),
        RASTER_MENU_FONT_KEY => (MENU, Source::Egui, true),
        RASTER_MENU_WIDE_FONT_KEY => (MENU_WIDE, Source::Egui, true),
        RASTER_MENU_TITLE_FONT_KEY => (MENU_TITLE, Source::Egui, true),
        RASTER_TIMER_FONT_KEY => (TIMER, Source::Egui, true),
        CUSTOM_NUMERIC_FONT_KEY => (system_look(Role::Numeric), Source::System(Role::Numeric), true),
        CUSTOM_LABEL_FONT_KEY => (system_look(Role::Label), Source::System(Role::Label), true),
        CUSTOM_LABEL_WIDE_FONT_KEY => (system_look(Role::LabelWide), Source::System(Role::LabelWide), true),
        CUSTOM_DISPLAY_FONT_KEY => (system_look(Role::Display), Source::System(Role::Display), true),
        CUSTOM_DISPLAY_NUMERIC_FONT_KEY => {
            (system_look(Role::DisplayNumeric), Source::System(Role::DisplayNumeric), true)
        }
        _ => return None,
    };
    Some(Face { look, source, upright })
}

/// The look of a system role: the font's own proportions when the system has a font for it, the bundled font narrowed
/// when it has not.
fn system_look(role: Role) -> Look {
    role_look(role, system_fonts::font(role, "").is_some())
}

/// The look of `role` in a system font (`system`) or in the bundled one.
fn role_look(role: Role, system: bool) -> Look {
    match (role, system) {
        (Role::Numeric, true) => CUSTOM_NUMERIC,
        (Role::Label, true) => CUSTOM_LABEL,
        (Role::LabelWide, true) => CUSTOM_LABEL_WIDE,
        (Role::Display, true) => CUSTOM_DISPLAY,
        (Role::DisplayNumeric, true) => CUSTOM_DISPLAY_NUMERIC,
        (Role::Display | Role::DisplayNumeric, false) => CONDENSED_DISPLAY,
        (Role::Numeric, false) => CONDENSED_NUMERIC,
        (Role::Label, false) => CONDENSED_LABEL,
        (Role::LabelWide, false) => CONDENSED_LABEL_WIDE,
    }
}

/// The font `source` draws `text` in, or `None` when it does not load. Custom text no font of its role has the letters
/// for draws in the egui proportional font.
fn source_font(source: Source, text: &str) -> Option<&'static FontArc> {
    match source {
        Source::Egui => font(),
        Source::EguiMono => mono_font(),
        Source::System(role) => system_fonts::font(role, text).or_else(font),
    }
}

/// The width of a string drawn in the face `key` at text scale `scale`, in FEng units, as the presenter draws it. `None`
/// for a key that is not rasterised text, or when the font does not load.
pub fn width_units(key: u32, text: &str, scale: f32) -> Option<f32> {
    let face = face(key)?;
    let font = source_font(face.source, text)?;
    let line = Line::of(font, face.sized());
    let height = line.height.ceil().max(1.0);
    let width = (advance(font, text, face.look, face.tabular()) * line.grown).ceil().max(1.0) * face.look.widen;
    Some(scale * UNITS_PER_SCALE * width.ceil() / height * UNITS_ASPECT)
}

/// A line of text at the raster height: how tall it is, where its baseline is from its top, and how much larger the glyphs
/// are drawn than the font's own line would have them.
#[derive(Clone, Copy)]
struct Line {
    height: f32,
    baseline: f32,
    grown: f32,
}

impl Line {
    /// The line of `font`: its own, or with `capped` one [`LINE_OF_CAPS`] of its capitals high, with them in the middle.
    fn of(font: &FontArc, capped: bool) -> Self {
        let scaled = font.as_scaled(PxScale::from(RASTER_HEIGHT_PX));
        let own = Self { height: scaled.ascent() - scaled.descent(), baseline: scaled.ascent(), grown: 1.0 };
        let capital = font.outline_glyph(font.glyph_id('H').with_scale(PxScale::from(RASTER_HEIGHT_PX)));
        let Some(capital) = capital.filter(|_| capped) else { return own };
        let caps = RASTER_HEIGHT_PX / LINE_OF_CAPS;
        let grown = caps / capital.px_bounds().height().max(1.0);
        Self { height: RASTER_HEIGHT_PX, baseline: (RASTER_HEIGHT_PX + caps) / 2.0, grown }
    }
}

/// The pen position after `text`: the sum of the glyph advances, each but the last followed by the look's tracking.
fn advance(font: &FontArc, text: &str, look: Look, tabular: bool) -> f32 {
    let last = text.chars().count().saturating_sub(1);
    let lead = lead(font, text, tabular);
    let step = |k: usize, ch: char| match lead {
        Some(lead) if k == 0 => lead.step,
        _ => cell(font, ch, tabular),
    };
    text.chars().enumerate().map(|(k, ch)| step(k, ch) + gap(look, k, last)).sum()
}

/// The first digit of a number set in tabular digits: how far the next one is, and how far the digit moves in its cell.
#[derive(Clone, Copy)]
struct Lead {
    step: f32,
    shift: f32,
}

/// The leading digit of `text` at the raster height, when more digits follow it in a tabular face. It takes the room its
/// own outline needs, with the `0`'s space at both sides: a narrow `1` in a full cell leaves a hole before the rest of
/// the number. Only the first digit does, so no digit after it moves as the number changes.
fn lead(font: &FontArc, text: &str, tabular: bool) -> Option<Lead> {
    let mut chars = text.chars();
    let (first, next) = (chars.next()?, chars.next()?);
    if !tabular || !first.is_ascii_digit() || !next.is_ascii_digit() {
        return None;
    }
    let bounds = |ch: char| {
        let glyph = font.glyph_id(ch).with_scale(PxScale::from(RASTER_HEIGHT_PX));
        font.outline_glyph(glyph).map(|outline| outline.px_bounds())
    };
    let (ink, zero) = (bounds(first)?, bounds('0')?);
    let own = font.as_scaled(PxScale::from(RASTER_HEIGHT_PX)).h_advance(font.glyph_id(first));
    let step = ink.width() + 2.0 * zero.min.x.max(0.0);
    // The renderer centres a glyph's advance in its cell: the rest of the way puts the outline's middle there.
    Some(Lead { step, shift: own / 2.0 - (ink.min.x + ink.max.x) / 2.0 })
}

/// The advance of `ch` at the raster height: its own, or the `0`'s for a digit when the digits are `tabular`.
fn cell(font: &FontArc, ch: char, tabular: bool) -> f32 {
    let scaled = font.as_scaled(PxScale::from(RASTER_HEIGHT_PX));
    let sized = match tabular && ch.is_ascii_digit() {
        true => '0',
        false => ch,
    };
    scaled.h_advance(font.glyph_id(sized))
}

/// The space after the glyph `k` of a string whose last glyph is `last`: the tracking, and none after the last one, so a
/// right-aligned string ends on its edge.
fn gap(look: Look, k: usize, last: usize) -> f32 {
    if k == last {
        return 0.0;
    }
    look.tracking * RASTER_HEIGHT_PX
}

/// The font, once: the egui default proportional font, bundled with egui.
static FONT: OnceLock<Option<FontArc>> = OnceLock::new();
/// The egui monospace font (Hack), once: the one the FPS overlay draws in.
static MONO_FONT: OnceLock<Option<FontArc>> = OnceLock::new();

fn font() -> Option<&'static FontArc> {
    FONT.get_or_init(|| FontArc::try_from_slice(epaint_default_fonts::UBUNTU_LIGHT).ok()).as_ref()
}

fn mono_font() -> Option<&'static FontArc> {
    MONO_FONT.get_or_init(|| FontArc::try_from_slice(epaint_default_fonts::HACK_REGULAR).ok()).as_ref()
}

/// The keys of the fallback text: a FEng string with characters its font lacks, drawn in the language's fallback fonts
/// (`docs/specs/localization.md` section 5). The low byte is the language generation, so an image drawn before a
/// language change is not reused after it.
const RASTER_FALLBACK_BASE: u32 = 0x5241_4600;

/// The key of fallback text in the current language.
pub fn fallback_key() -> u32 {
    RASTER_FALLBACK_BASE | (crate::i18n::generation() & 0xFF) as u32
}

/// The language packs' fonts, by file, once each (`None` for a file that does not load).
static PACK_FONTS: Mutex<Vec<(PathBuf, Option<FontArc>)>> = Mutex::new(Vec::new());

fn pack_font(path: &Path) -> Option<FontArc> {
    let mut fonts = PACK_FONTS.lock().unwrap_or_else(PoisonError::into_inner);
    if let Some((_, font)) = fonts.iter().find(|(p, _)| p == path) {
        return font.clone();
    }
    let font = std::fs::read(path).ok().and_then(|bytes| FontArc::try_from_vec(bytes).ok());
    if font.is_none() {
        log::warn!("{}: not a font this build can read", path.display());
    }
    fonts.push((path.to_path_buf(), font.clone()));
    font
}

/// The fallback fonts, first choice first: the current language's pack fonts, then the bundled proportional font (Latin,
/// Greek and Cyrillic).
fn fallback_fonts() -> Vec<FontArc> {
    let mut out: Vec<FontArc> = crate::i18n::current().fonts.iter().filter_map(|path| pack_font(path)).collect();
    out.extend(font().cloned());
    out
}

/// A line of text as a white image in the fallback fonts, each character from the first font that has it. Sized like
/// [`render`]: `RASTER_HEIGHT_PX` tall in the first font's metrics.
pub fn render_fallback(text: &str) -> Option<Image> {
    let chain = fallback_fonts();
    let first = chain.first()?;
    let scale = PxScale::from(RASTER_HEIGHT_PX);
    let metrics = first.as_scaled(scale);
    let ascent = metrics.ascent();
    let height = (metrics.ascent() - metrics.descent()).ceil().max(1.0) as u32;
    let mut glyphs = Vec::new();
    let mut pen = 0.0_f32;
    for ch in text.chars() {
        let font = chain.iter().find(|f| f.glyph_id(ch).0 != 0).unwrap_or(first);
        let id = font.glyph_id(ch);
        glyphs.push((font, id.with_scale_and_position(scale, ab_glyph::point(pen, ascent))));
        pen += font.as_scaled(scale).h_advance(id);
    }
    let width = pen.ceil().max(1.0) as u32;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for (font, glyph) in glyphs {
        let Some(outlined) = font.outline_glyph(glyph) else { continue };
        let bounds = outlined.px_bounds();
        outlined.draw(|x, y, coverage| {
            let px = bounds.min.x as i64 + i64::from(x);
            let py = bounds.min.y as i64 + i64::from(y);
            if px < 0 || py < 0 || px >= i64::from(width) || py >= i64::from(height) {
                return;
            }
            let at = (py as u32 * width + px as u32) as usize * 4;
            let alpha = (coverage * 255.0).round() as u8;
            let kept = alpha.max(rgba[at + 3]);
            rgba[at..at + 4].copy_from_slice(&[255, 255, 255, kept]);
        });
    }
    Some(Image { width, height, rgba, blend: 1 })
}

/// The string as a white image `px` pixels tall in `face`, its glyphs drawn at that size rather than scaled to it: the
/// Custom faces, which stay sharp at every size. `None` when the font does not load.
pub fn render_at(text: &str, face: Face, px: f32) -> Option<Image> {
    let font = source_font(face.source, text)?;
    let scale = PxScale { x: px * face.look.widen, y: px };
    let look = Look { widen: 1.0, bold: (face.look.bold as f32 * px / RASTER_HEIGHT_PX).round() as u32, ..face.look };
    Some(render_scaled(text, Face { look, ..face }, font, scale))
}

/// The string as a white image, in the font and look of `face`, or `None` when the font does not load. See
/// [`render_with`].
pub fn render(text: &str, face: Face) -> Option<Image> {
    Some(render_with(text, face, source_font(face.source, text)?))
}

/// The string as a white image with its coverage in the alpha channel, `RASTER_HEIGHT_PX` tall, drawn in `font` as
/// `face` says. With tabular digits, each digit is centred in a cell as wide as the `0`.
fn render_with(text: &str, face: Face, font: &FontArc) -> Image {
    render_scaled(text, face, font, PxScale::from(RASTER_HEIGHT_PX))
}

/// [`render_with`] at the glyph size `size`.
fn render_scaled(text: &str, face: Face, font: &FontArc, size: PxScale) -> Image {
    let (look, tabular) = (face.look, face.tabular());
    let line = Line::of(font, face.sized());
    let ascent = line.baseline * size.y / RASTER_HEIGHT_PX;
    let height = (line.height * size.y / RASTER_HEIGHT_PX).ceil().max(1.0) as u32;
    let size = PxScale { x: size.x * line.grown, y: size.y * line.grown };
    let scaled = font.as_scaled(size);
    let mut glyphs = Vec::new();
    let mut pen = 0.0_f32;
    let last = text.chars().count().saturating_sub(1);
    for (k, ch) in text.chars().enumerate() {
        let id = font.glyph_id(ch);
        let own = Lead { step: cell(font, ch, tabular), shift: 0.0 };
        let Lead { step, shift } = lead(font, text, tabular).filter(|_| k == 0).unwrap_or(own);
        let (step, shift) = (step * size.x / RASTER_HEIGHT_PX, shift * size.x / RASTER_HEIGHT_PX);
        let x = pen + shift + (step - scaled.h_advance(id)) / 2.0;
        glyphs.push(id.with_scale_and_position(scaled.scale(), ab_glyph::point(x, ascent)));
        pen += step + gap(look, k, last) * size.x / RASTER_HEIGHT_PX;
    }
    let width = pen.ceil().max(1.0) as u32;
    let mut rgba = vec![0u8; (width * height * 4) as usize];
    for glyph in glyphs {
        let Some(outlined) = font.outline_glyph(glyph) else { continue };
        let bounds = outlined.px_bounds();
        outlined.draw(|x, y, coverage| {
            let px = bounds.min.x as i64 + i64::from(x);
            let py = bounds.min.y as i64 + i64::from(y);
            if px < 0 || py < 0 || px >= i64::from(width) || py >= i64::from(height) {
                return;
            }
            let at = (py as u32 * width + px as u32) as usize * 4;
            // Most pixels are wholly in or out of the stroke, and a power costs more than all the rest of one.
            let weighed = if coverage > 0.0 && coverage < 1.0 { coverage.powf(look.weight) } else { coverage };
            let alpha = (weighed * 255.0).round() as u8;
            let kept = alpha.max(rgba[at + 3]);
            rgba[at..at + 4].copy_from_slice(&[255, 255, 255, kept]);
        });
    }
    embolden(&mut rgba, width as usize, height as usize, look.bold as usize);
    stretch(Image { width, height, rgba, blend: 1 }, look.widen)
}

/// Thickens every stroke by `radius` pixels in all directions: each pixel takes the largest coverage within the radius.
/// Done in two passes, along the rows and then along the columns.
fn embolden(rgba: &mut [u8], width: usize, height: usize, radius: usize) {
    if radius == 0 {
        return;
    }
    spread(rgba, height, width, (width, 1), radius);
    spread(rgba, width, height, (1, width), radius);
}

/// One pass of [`embolden`]: `lines` lines of `len` pixels, a line `stride.0` apart and a pixel `stride.1` apart.
fn spread(rgba: &mut [u8], lines: usize, len: usize, stride: (usize, usize), radius: usize) {
    let coverage: Vec<u8> = rgba.iter().skip(3).step_by(4).copied().collect();
    for line in 0..lines {
        for at in 0..len {
            let (lo, hi) = (at.saturating_sub(radius), (at + radius).min(len - 1));
            let best = (lo..=hi).map(|k| coverage[line * stride.0 + k * stride.1]).max().unwrap_or(0);
            let index = line * stride.0 + at * stride.1;
            rgba[index * 4..index * 4 + 4].copy_from_slice(&[255, 255, 255, best]);
        }
    }
}

/// The image stretched horizontally to `factor` times its width, with the alpha interpolated between the source columns.
/// A factor of 1 returns the image as it is.
fn stretch(image: Image, factor: f32) -> Image {
    if factor == 1.0 {
        return image;
    }
    let (w, h) = (image.width as usize, image.height as usize);
    let new_w = (image.width as f32 * factor).ceil().max(1.0) as usize;
    let mut rgba = vec![0u8; new_w * h * 4];
    for y in 0..h {
        for x in 0..new_w {
            let src = ((x as f32 + 0.5) / factor - 0.5).clamp(0.0, (w - 1) as f32);
            let (x0, t) = (src.floor() as usize, src - src.floor());
            let x1 = (x0 + 1).min(w - 1);
            let alpha = |col: usize| f32::from(image.rgba[(y * w + col) * 4 + 3]);
            let kept = alpha(x0) * (1.0 - t) + alpha(x1) * t;
            let at = (y * new_w + x) * 4;
            rgba[at..at + 4].copy_from_slice(&[255, 255, 255, kept.round() as u8]);
        }
    }
    Image { width: new_w as u32, height: image.height, rgba, blend: image.blend }
}

#[cfg(test)]
#[path = "raster_text_tests.rs"]
mod tests;
