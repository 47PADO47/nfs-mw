//! The Blacklist on the safe house's wall, written with the career's own standing. The room's stage file has a wall with
//! the list chalked on it, small and always the same; under the Custom look this module draws that wall again in high
//! resolution: the old chalk wiped off, the rivals written by hand, the beaten ones struck through and the next one
//! ringed. The original look keeps the game's picture. Spec: `docs/specs/custom-hud/safehouse-board.md`.
//!
//! - [`letters`]: the hand, as strokes. - [`chalk`]: a stroke of chalk on a rough wall. - [`wall`]: the wiped wall.
//! - [`writing`]: the list's lines and marks. - [`shelf`]: the board drawn ahead of the visit.

mod chalk;
mod letters;
mod rows;
mod shelf;
mod wall;
mod writing;

use std::time::{Duration, Instant};

use blackbox_gfx::{PixelFormat, RenderBackend, TextureDesc, TextureHandle};

use game_install::GameDir;

use self::shelf::Found;
pub use self::shelf::look_ahead;
use self::wall::Picture;
pub use self::writing::{Line, State};
use super::room::RoomData;

/// `CRIB1_BLACKLIGHT`, the wall with the list.
pub const TEXTURE: u32 = 0x9A18_8BC4;
/// The drawn board's size: 1.3 mm a pixel, what a 4K screen shows of it from the board's camera.
const WIDTH: usize = 3072;
const HEIGHT: usize = 2048;
/// The white chalk and the coloured one, 0 to 1.
const WHITE: [f32; 3] = [0.66, 0.66, 0.63];
const MARK: [f32; 3] = [0.80, 0.48, 0.15];
/// How much darker the wall is under the writing.
const DARKER: f32 = 0.38;
/// The longest the room, or the camera on its way to the board, waits for a board that was not drawn ahead.
const WAIT: Duration = Duration::from_millis(800);

/// The board drawn for a list, on its way to the renderer: every level of its picture, largest first.
struct Drawn(Vec<Vec<u8>>);

/// The board of the safe house that is up.
pub struct Blackboard {
    dir: GameDir,
    /// The game's own picture, which the drawn one takes the place of.
    stock: TextureHandle,
    drawn: Option<TextureHandle>,
    /// The list the wall shows; `None` for the game's picture.
    shown: Option<Vec<Line>>,
    /// Since when the wanted board is missing.
    missing: Option<Instant>,
}

impl Blackboard {
    /// The board of the safe house of `dir`, whose wall is drawn from `stock`.
    pub fn new(dir: GameDir, stock: TextureHandle) -> Self {
        Self { dir, stock, drawn: None, shown: None, missing: None }
    }

    /// Whether the wall is about to change, so that it is better not looked at yet. Never for longer than [`WAIT`].
    pub fn unfinished(&self) -> bool {
        self.missing.is_some_and(|since| since.elapsed() < WAIT)
    }

    /// Makes the wall show `wanted`, or the game's own picture without a list. The board is mostly on the shelf already;
    /// one that is not is drawn on a worker, and the wall keeps what it has until that is done.
    pub fn update(&mut self, renderer: &mut dyn RenderBackend, wanted: Option<Vec<Line>>) {
        if self.shown == wanted {
            return;
        }
        let Some(wanted) = wanted else { return self.wipe(renderer) };
        self.missing.get_or_insert_with(Instant::now);
        match shelf::take(&wanted) {
            Found::Done(drawn) => self.show(renderer, wanted, drawn),
            Found::Nothing => shelf::prepare(&self.dir, wanted),
            Found::Drawing => {}
        }
    }

    /// The picture on the wall goes back to the game's.
    fn wipe(&mut self, renderer: &mut dyn RenderBackend) {
        (self.shown, self.missing) = (None, None);
        shelf::hung(None);
        let Some(drawn) = self.drawn.take() else { return };
        renderer.redirect_texture(self.stock, None);
        renderer.destroy_texture(drawn);
    }

    /// Hangs up what was drawn for `lines`. A wall that could not be read stays the game's, and is not tried again
    /// for the same list.
    fn show(&mut self, renderer: &mut dyn RenderBackend, lines: Vec<Line>, drawn: Option<Drawn>) {
        shelf::hung(Some(lines.clone()));
        (self.shown, self.missing) = (Some(lines), None);
        let Some(Drawn(levels)) = drawn else { return };
        let mips = levels.iter().map(Vec::as_slice).collect();
        let (width, height) = (WIDTH as u32, HEIGHT as u32);
        let desc = TextureDesc { label: "safe house board", width, height, format: PixelFormat::Rgba8, mips };
        let handle = renderer.create_texture(&desc);
        renderer.redirect_texture(self.stock, Some(handle));
        if let Some(old) = self.drawn.replace(handle) {
            renderer.destroy_texture(old);
        }
    }

    /// Frees the drawn picture. The room is going, and its own picture with it.
    pub fn release(mut self, renderer: &mut dyn RenderBackend) {
        self.wipe(renderer);
    }
}

/// The wall of `data` with `lines` on it.
fn draw(data: &RoomData, lines: &[Line]) -> Option<Drawn> {
    let _trace = blackbox_trace::scope("Frontend: draw the safe house's board");
    let stock = data.texture(TEXTURE)?;
    let rgba = blackbox_tpk::decode_rgba8(stock)?;
    let stock = Picture::from_rgba(stock.width as usize, stock.height as usize, &rgba)?;
    let mut wall = stock.wiped().enlarged(WIDTH, HEIGHT).slated(DARKER);
    let chalks = writing::write(lines, WIDTH, HEIGHT);
    chalks.white.over(&mut wall.rgb, WHITE, 3);
    chalks.mark.over(&mut wall.rgb, MARK, 4);
    Some(Drawn(levels(wall.into_rgba(), WIDTH, HEIGHT)))
}

/// `rgba` and its smaller levels, each half the one before, down to one pixel.
fn levels(rgba: Vec<u8>, mut width: usize, mut height: usize) -> Vec<Vec<u8>> {
    let mut levels = vec![rgba];
    while width > 1 || height > 1 {
        let from = &levels[levels.len() - 1];
        let (w, h) = ((width / 2).max(1), (height / 2).max(1));
        let mut to = vec![0; w * h * 4];
        rows::rows(&mut to, w * 4, |y, row| {
            for (x, pixel) in row.as_chunks_mut::<4>().0.iter_mut().enumerate() {
                let at =
                    |dx: usize, dy: usize| ((2 * y + dy).min(height - 1) * width + (2 * x + dx).min(width - 1)) * 4;
                let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                *pixel = std::array::from_fn(|c| (four.iter().map(|i| u32::from(from[i + c])).sum::<u32>() / 4) as u8);
            }
        });
        levels.push(to);
        (width, height) = (w, h);
    }
    levels
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
