//! The start screen's picture, drawn into plain pixels: the loading screen's word and running light at the bottom left on
//! the look's dark ground (`ui/theme/custom/menu/loading.rs`), and under a long shader build a line that says how far it
//! is. The Original look gets the same line without the stencil and with a thin bar.

use ab_glyph::{Font, FontArc, Glyph, PxScale, ScaleFont, point};
use blackbox_gpu_passes::compile::Progress;

use crate::ui::system_fonts::{Role, font};

/// Sizes in units of a 480 units high window, as the menus have them.
const HEIGHT: f32 = 480.0;
const LEFT: f32 = 40.0;
const WORD_Y: f32 = 426.0;
const BAR_Y: f32 = 447.0;
const LINE_Y: f32 = 460.0;
const WORD_SIZE: f32 = 22.0;
const LINE_SIZE: f32 = 9.5;
/// The strip that changes: from `TOP` to the bottom, `WIDTH` units wide.
const TOP: f32 = 408.0;
const WIDTH: f32 = 420.0;
/// The bar of the Custom look: its segments, one's size and pitch. The running light goes round `LAPS` times a second.
const SEGMENTS: usize = 24;
const SEGMENT: (f32, f32) = (9.0, 5.0);
const PITCH: f32 = 11.0;
const LAPS: f32 = 0.75;
const TAIL: f32 = 0.45;
/// The bar of the Original look is one line.
const LINE_BAR: f32 = 1.5;
/// Seconds of shader work before the line about it comes: a short build only shows the light.
const PATIENCE: f32 = 1.5;

/// A colour as red, green and blue.
type Rgb = [u8; 3];
const INK: Rgb = [0x08, 0x0A, 0x0E];
const BLACK: Rgb = [0, 0, 0];
const SIGNAL: Rgb = [0xFF, 0xB2, 0x1E];
const PAPER: Rgb = [0xEC, 0xEE, 0xF0];

/// What the screen has to say at one moment.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    /// Seconds since the window opened.
    pub clock: f32,
    /// Seconds shaders have been built, and how far they are. `None` when none are.
    pub shaders: Option<(f32, Progress)>,
}

impl State {
    /// The shader build worth telling about: it has gone on for a while and is not over.
    fn told(&self) -> Option<Progress> {
        let (seconds, progress) = self.shaders?;
        (seconds >= PATIENCE && progress.built < progress.known).then_some(progress)
    }
}

/// The ground the whole window has.
pub fn ground(custom: bool) -> Rgb {
    match custom {
        true => INK,
        false => BLACK,
    }
}

/// Pixels of the strip at the bottom left of a window, 0x00RRGGBB, top row first.
pub struct Strip {
    /// The strip's top in the window.
    #[cfg_attr(not(windows), expect(dead_code, reason = "only the Windows window places the strip"))]
    pub top: i32,
    pub width: i32,
    pub height: i32,
    pub pixels: Vec<u32>,
}

/// Draws the strip of a window of `size` pixels.
pub fn strip(custom: bool, size: [i32; 2], state: &State, words: &Words) -> Strip {
    let unit = size[1].max(1) as f32 / HEIGHT;
    let top = (TOP * unit) as i32;
    let (width, height) = (((WIDTH * unit) as i32).min(size[0]).max(1), (size[1] - top).max(1));
    let ground = ground(custom);
    let mut canvas = Canvas { width, height, pixels: vec![ground.map(f32::from); (width * height) as usize] };
    let come = (state.clock / 0.3).clamp(0.0, 1.0);
    let y = |units: f32| (units - TOP) * unit;
    let told = state.told();
    let (word, role) = match custom {
        true => (words.loading.to_uppercase(), Role::DisplayNumeric),
        false => (words.loading.clone(), Role::Label),
    };
    canvas.text(role, &word, [LEFT * unit, y(WORD_Y)], WORD_SIZE * unit * if custom { 1.0 } else { 0.7 }, PAPER, come);
    match custom {
        true => canvas.segments([LEFT * unit, y(BAR_Y)], unit, told, state.clock, come),
        false => canvas.line([LEFT * unit, y(BAR_Y)], unit, told, state.clock, come),
    }
    if let Some(progress) = told {
        let line = (words.shaders)(progress);
        canvas.text(Role::Label, &line, [LEFT * unit, y(LINE_Y)], LINE_SIZE * unit, PAPER, 0.75);
    }
    Strip { top, width, height, pixels: canvas.finish() }
}

/// The words of the screen in the player's language.
pub struct Words {
    pub loading: String,
    pub shaders: Box<dyn Fn(Progress) -> String + Send>,
}

fn share(progress: Progress) -> f32 {
    progress.built as f32 / progress.known.max(1) as f32
}

/// How bright the running light is `along` the bar (0 to 1) at `clock`: 1 at its head, falling to 0 behind it.
fn light(along: f32, clock: f32) -> f32 {
    let behind = (clock * LAPS).rem_euclid(1.0) * (1.0 + TAIL) - along;
    match (0.0..TAIL).contains(&behind) {
        true => 1.0 - behind / TAIL,
        false => 0.0,
    }
}

struct Canvas {
    width: i32,
    height: i32,
    pixels: Vec<[f32; 3]>,
}

impl Canvas {
    fn blend(&mut self, x: i32, y: i32, colour: Rgb, alpha: f32) {
        if x < 0 || y < 0 || x >= self.width || y >= self.height {
            return;
        }
        let pixel = &mut self.pixels[(y * self.width + x) as usize];
        for (under, over) in pixel.iter_mut().zip(colour) {
            *under += (f32::from(over) - *under) * alpha.clamp(0.0, 1.0);
        }
    }

    /// A box with soft edges, so it lands between pixels.
    fn fill(&mut self, [left, top]: [f32; 2], [width, height]: [f32; 2], colour: Rgb, alpha: f32) {
        let cover = |at: i32, from: f32, length: f32| ((at + 1) as f32).min(from + length) - (at as f32).max(from);
        for y in top.floor() as i32..(top + height).ceil() as i32 {
            for x in left.floor() as i32..(left + width).ceil() as i32 {
                let inside = cover(x, left, width).clamp(0.0, 1.0) * cover(y, top, height).clamp(0.0, 1.0);
                self.blend(x, y, colour, alpha * inside);
            }
        }
    }

    fn segments(&mut self, [left, middle]: [f32; 2], unit: f32, told: Option<Progress>, clock: f32, come: f32) {
        for i in 0..SEGMENTS {
            let along = i as f32 / SEGMENTS as f32;
            let lit = match told {
                Some(progress) => (share(progress) * SEGMENTS as f32 - i as f32).clamp(0.0, 1.0),
                None => light(along, clock),
            };
            let at = [left + i as f32 * PITCH * unit, middle - SEGMENT.1 * unit / 2.0];
            let size = [SEGMENT.0 * unit, SEGMENT.1 * unit];
            self.fill(at, size, PAPER, 0.12 * come);
            self.fill(at, size, SIGNAL, lit * come);
        }
    }

    fn line(&mut self, [left, middle]: [f32; 2], unit: f32, told: Option<Progress>, clock: f32, come: f32) {
        let (length, height) = (SEGMENTS as f32 * PITCH * unit, LINE_BAR * unit);
        let top = middle - height / 2.0;
        self.fill([left, top], [length, height], PAPER, 0.15 * come);
        if let Some(progress) = told {
            self.fill([left, top], [length * share(progress), height], PAPER, 0.85 * come);
            return;
        }
        let steps = 96;
        let step = length / steps as f32;
        for i in 0..steps {
            let lit = light(i as f32 / steps as f32, clock);
            self.fill([left + i as f32 * step, top], [step, height], PAPER, 0.85 * lit * come);
        }
    }

    /// `text` from `left`, its capitals centred on `middle`, `size` pixels high.
    fn text(&mut self, role: Role, text: &str, [left, middle]: [f32; 2], size: f32, colour: Rgb, alpha: f32) {
        let Some(font) = font(role, text) else { return };
        let scale = PxScale::from(size);
        let capital = font.outline_glyph(font.glyph_id('H').with_scale(scale));
        let baseline = middle + capital.map_or(size * 0.35, |glyph| glyph.px_bounds().height() / 2.0);
        for glyph in laid_out(font, text, scale, [left, baseline]) {
            let Some(outline) = font.outline_glyph(glyph) else { continue };
            let bounds = outline.px_bounds();
            outline.draw(|x, y, cover| {
                self.blend(bounds.min.x as i32 + x as i32, bounds.min.y as i32 + y as i32, colour, cover * alpha);
            });
        }
    }

    fn finish(self) -> Vec<u32> {
        let packed = |pixel: [f32; 3]| pixel.iter().fold(0u32, |all, part| (all << 8) | (part.round() as u32).min(255));
        self.pixels.into_iter().map(packed).collect()
    }
}

fn laid_out(font: &FontArc, text: &str, scale: PxScale, [left, baseline]: [f32; 2]) -> Vec<Glyph> {
    let scaled = font.as_scaled(scale);
    let mut x = left;
    let mut before = None;
    text.chars()
        .map(|letter| {
            let id = font.glyph_id(letter);
            x += before.map_or(0.0, |before| scaled.kern(before, id));
            let glyph = id.with_scale_and_position(scale, point(x, baseline));
            x += scaled.h_advance(id);
            before = Some(id);
            glyph
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Words {
        Words { loading: "Loading".into(), shaders: Box::new(|p| format!("{} of {}", p.built, p.known)) }
    }

    fn building(seconds: f32, built: u32, known: u32) -> State {
        State { clock: 5.0, shaders: Some((seconds, Progress { built, known })) }
    }

    #[test]
    fn a_short_build_is_not_worth_a_line() {
        assert_eq!(building(0.5, 3, 90).told(), None, "the player hardly sees it");
        assert_eq!(building(4.0, 90, 90).told(), None, "nothing is left");
        assert!(building(4.0, 30, 90).told().is_some());
    }

    #[test]
    fn the_bar_is_the_real_share() {
        let lit = |built| {
            let strip = strip(true, [1280, 720], &building(4.0, built, 100), &words());
            let row = ((BAR_Y - TOP) * 1.5) as i32 * strip.width;
            let row = &strip.pixels[row as usize..(row + strip.width) as usize];
            row.iter().filter(|&&pixel| pixel == 0x00FF_B21E).count()
        };
        assert_eq!(lit(0), 0);
        let (half, full) = (lit(50), lit(99));
        assert!(half > 0 && (half as f32 / full as f32 - 0.5).abs() < 0.05, "{half} of {full}");
    }

    #[test]
    fn both_looks_draw_on_any_window() {
        for custom in [true, false] {
            for size in [[3840, 2160], [640, 480], [320, 200], [1, 1]] {
                let strip = strip(custom, size, &building(4.0, 1, 2), &words());
                assert_eq!(strip.pixels.len(), (strip.width * strip.height) as usize);
                let ground = ground(custom).iter().fold(0u32, |all, &part| (all << 8) | u32::from(part));
                assert!(size[1] < 100 || strip.pixels.iter().any(|&pixel| pixel != ground), "{size:?} is empty");
            }
        }
    }
}
