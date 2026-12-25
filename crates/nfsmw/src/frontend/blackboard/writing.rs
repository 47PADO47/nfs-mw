//! What is written on the wall: the Blacklist from 1 at the top to 15 at the bottom, each rival in a line of its own, a
//! little crooked, where the game's own list has it. Beaten rivals are struck through and the one to beat next is ringed.
//! [ours]

use super::chalk::{Hand, Layer, Touch};
use super::letters::{GAP, Letter, SPACE, letter};

/// One rival's line.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Line {
    pub rank: u8,
    /// `Vince Kilic "TAZ" - Lexus IS300`.
    pub text: String,
    pub state: State,
}

/// How a rival stands on the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    Beaten,
    /// The one to beat next.
    Next,
    Waiting,
}

/// Where the game's list has each line, in thousandths of the board: the middle of its letters down the board, its number
/// and its words from the left.
const PLACES: [[f32; 3]; 15] = [
    [62.0, 145.0, 197.0],
    [128.0, 141.0, 224.0],
    [180.0, 150.0, 213.0],
    [236.0, 165.0, 216.0],
    [295.0, 152.0, 232.0],
    [349.0, 155.0, 235.0],
    [401.0, 170.0, 248.0],
    [457.0, 170.0, 250.0],
    [524.0, 153.0, 234.0],
    [588.0, 163.0, 246.0],
    [659.0, 136.0, 224.0],
    [727.0, 198.0, 276.0],
    [785.0, 146.0, 210.0],
    [850.0, 148.0, 212.0],
    [913.0, 150.0, 255.0],
];
/// The words end before this and the lines struck through them before that, thousandths: what the camera shows whole.
const RIGHT: f32 = 822.0;
const STRIKE_RIGHT: f32 = 838.0;
/// A capital's height, thousandths of the board's height, and how wide a letter is for its height.
const CAPITAL: f32 = 38.0;
const NARROW: f32 = 1.0;
/// The chalk's half width for a capital's height.
const CHALK: f32 = 0.082;
/// The lines struck through a name, as a share of that: thin enough to read the name behind them.
const STRIKE: f32 = 0.72;

/// The board's two chalks: the white the list is in, and the coloured one round the next rival.
pub struct Chalks {
    pub white: Layer,
    pub mark: Layer,
}

/// Writes `lines` on a board of `width` by `height` pixels.
pub fn write(lines: &[Line], width: usize, height: usize) -> Chalks {
    let mut chalks = Chalks { white: Layer::new(width, height), mark: Layer::new(width, height) };
    for line in lines {
        let Some(place) = usize::from(line.rank).checked_sub(1).and_then(|n| PLACES.get(n)) else { continue };
        let mut hand = Hand::new(u32::from(line.rank) * 7919);
        let [y, number, words] = *place;
        let across = |v: f32| v / 1000.0 * width as f32;
        let capital = CAPITAL / 1000.0 * height as f32 * (1.0 + hand.sway(0.06));
        let press = match line.state {
            State::Beaten => 0.86,
            State::Waiting => 0.94,
            State::Next => 1.0,
        };
        let pen = Pen { capital, press, slope: hand.sway(0.011) };
        let middle = y / 1000.0 * height as f32;
        let digits =
            pen.write(&mut chalks.white, &line.rank.to_string(), [across(number), middle], f32::MAX, &mut hand);
        let room = across(RIGHT) - across(words);
        let text = pen.write(&mut chalks.white, &line.text, [across(words), middle], room, &mut hand);
        match line.state {
            State::Beaten => {
                let ends = [across(number), digits.max(text), across(STRIKE_RIGHT)];
                pen.strike(&mut chalks.white, ends, middle, &mut hand);
            }
            State::Next => {
                pen.ring(&mut chalks.mark, [across(number), digits], middle, &mut hand);
                pen.underline(&mut chalks.mark, [across(words), text], middle, &mut hand);
            }
            State::Waiting => {}
        }
    }
    chalks
}

/// The hand while it writes one line.
struct Pen {
    capital: f32,
    press: f32,
    /// How much the line climbs or falls, height per width.
    slope: f32,
}

impl Pen {
    fn touch(&self, wide: f32, press: f32) -> Touch {
        Touch { half: self.capital * CHALK * wide, press }
    }

    /// Writes `text` from `start` (its left, the middle of its capitals) in at most `room` pixels. Returns where it ends.
    fn write(&self, layer: &mut Layer, text: &str, start: [f32; 2], room: f32, hand: &mut Hand) -> f32 {
        let letters: Vec<Option<Letter>> = text.chars().map(letter).collect();
        let whole: f32 = letters.iter().map(|l| l.as_ref().map_or(SPACE, |l| l.width + GAP)).sum();
        let unit = self.capital / 100.0;
        let across = (NARROW * unit).min(room / whole.max(1.0));
        let mut x = start[0];
        for letter in &letters {
            let Some(letter) = letter else {
                x += SPACE * across * (1.0 + hand.sway(0.25));
                continue;
            };
            let size = 1.0 + hand.sway(0.12);
            let (turn, rise) = (hand.sway(0.07), hand.sway(5.0));
            let bend = [hand.sway(5.0), hand.sway(5.0)];
            let top = start[1] - self.capital / 2.0 + self.slope * (x - start[0]);
            for stroke in &letter.strokes {
                let points: Vec<[f32; 2]> = stroke
                    .iter()
                    .map(|[px, py]| {
                        // Turned round its foot, bent a little, and each point a little off.
                        let (px, py) = (px * size, (py - 100.0) * size);
                        let sheared = px - py * turn + bend[0] * (py / 50.0).sin() + hand.sway(2.5);
                        let raised = 100.0 + py + px * turn * 0.6 + rise + bend[1] * (px / 40.0).sin() + hand.sway(2.5);
                        [x + sheared * across, top + raised * unit]
                    })
                    .collect();
                let press = self.press * (1.0 + hand.sway(0.14));
                layer.stroke(&points, self.touch(1.0, press), hand);
            }
            x += (letter.width * size + GAP * (1.0 + hand.sway(0.35))) * across;
        }
        x
    }

    /// A line struck through the rival, there and mostly back again, but never past `edge`.
    fn strike(&self, layer: &mut Layer, [from, to, edge]: [f32; 3], middle: f32, hand: &mut Hand) {
        let c = self.capital;
        let level = |x: f32| middle + self.slope * (x - from) + 0.12 * c;
        let (start, end) = (from - 0.5 * c, (to + (0.35 + hand.next() * 0.7) * c).min(edge));
        let mut pass = |left: f32, right: f32, off: f32, hand: &mut Hand| {
            let points: Vec<[f32; 2]> = (0..=6)
                .map(|k| {
                    let x = left + (right - left) * k as f32 / 6.0;
                    [x, level(x) + off * (k as f32 / 6.0 - 0.5) + hand.sway(0.26 * c)]
                })
                .collect();
            layer.stroke(&points, self.touch(STRIKE, 0.86), hand);
        };
        let climb = hand.sway(0.8 * c);
        pass(start, end, climb, hand);
        if hand.next() > 0.45 {
            let (back, climb) = (hand.next() * 0.5 * (end - start), -0.6 * c * hand.next());
            pass(end, start + back, climb, hand);
        }
    }

    /// A ring round the rank, which overshoots where it closes.
    fn ring(&self, layer: &mut Layer, [from, to]: [f32; 2], middle: f32, hand: &mut Hand) {
        let c = self.capital;
        let (centre, wide, tall) = ((from + to) / 2.0 - 0.06 * c, (to - from) / 2.0 + 0.62 * c, 0.92 * c);
        let points: Vec<[f32; 2]> = (0..=19)
            .map(|k| {
                let angle = -2.0 + k as f32 * 0.37;
                let grow = 0.94 + 0.012 * k as f32;
                [
                    centre + angle.cos() * wide * grow + hand.sway(0.04 * c),
                    middle + angle.sin() * tall * grow + hand.sway(0.04 * c),
                ]
            })
            .collect();
        layer.stroke(&points, self.touch(1.2, 0.84), hand);
    }

    /// Two quick lines under the name.
    fn underline(&self, layer: &mut Layer, [from, to]: [f32; 2], middle: f32, hand: &mut Hand) {
        let c = self.capital;
        for (down, right) in [(0.86, 1.0), (1.06, 0.72)] {
            let end = from + (to - from) * right;
            let points: Vec<[f32; 2]> = (0..=4)
                .map(|k| {
                    let x = from + (end - from) * k as f32 / 4.0;
                    [x, middle + self.slope * (x - from) + down * c + hand.sway(0.05 * c)]
                })
                .collect();
            layer.stroke(&points, self.touch(1.1, 0.8), hand);
        }
    }
}
