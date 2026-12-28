//! The installed Top 15 badge. Keep both the arrow and the car, including the original
//! leading one on two-digit stages. Work only inside the window occupied by the digits.

use glam::{Vec2, vec2};

use super::outline::{line, rounded};
use super::{Image, ink, sample};

pub(super) fn numbered(mut badge: Image, stage: u8) -> Image {
    let side = badge.width;
    if side != badge.height || !(64..=512).contains(&side) || !(1..=14).contains(&stage) {
        return badge;
    }
    let step = 64.0 / side as f32;
    let original = badge.clone();
    let (begin, centre) = match stage {
        10.. => (30.0, 37.25),
        _ => (19.0, 32.2),
    };
    for (i, dst) in badge.rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        let at = (vec2((i % side as usize) as f32, (i / side as usize) as f32) + 0.5) * step;
        if !(begin..44.0).contains(&at.x) || !(23.0..46.0).contains(&at.y) {
            continue;
        }
        let p = at - vec2(centre, 34.0);
        let pixel = match stage % 10 {
            1 if (-5.0..6.0).contains(&p.x) => sample(&original, vec2(24.0 + p.x, at.y)),
            5 if (-7.0..7.0).contains(&p.x) => sample(&original, vec2(37.0 + p.x, at.y)),
            digit => {
                let d = distance(digit, vec2(p.x + p.y * 0.028, p.y));
                ink((0.5 - d / step.max(0.55)).clamp(0.0, 1.0), 1.0)
            }
        };
        *dst = pixel;
    }
    badge
}

/// Condensed numerals with broad stems and tight counters.
fn distance(digit: u8, p: Vec2) -> f32 {
    let bar = |x, y, w, h| rounded(p - vec2(x, y), w, h, 0.3);
    let loop_at = |y, h| {
        let q = p - vec2(0.0, y);
        rounded(q, 6.55, h, 5.2).max(-rounded(q, 1.62, h - 3.65, 1.5))
    };
    match digit {
        0 => loop_at(0.0, 11.0),
        2 => {
            let cap = loop_at(-5.0, 6.0).max(p.y + 4.0);
            let slope = line(p, vec2(3.9, -4.4), vec2(-4.1, 7.5)) - 2.45;
            cap.min(slope).min(bar(0.0, 8.95, 6.6, 2.05))
        }
        3 => loop_at(-5.0, 6.0).min(loop_at(4.5, 6.5)).max(-bar(-5.1, -0.75, 3.95, 3.75)),
        4 => {
            let slope = line(p, vec2(2.2, -8.8), vec2(-4.9, 3.5)) - 2.1;
            slope.min(bar(0.0, 3.8, 6.7, 1.95)).min(bar(2.9, 0.0, 2.4, 10.95))
        }
        6 => distance(9, -p),
        7 => (line(p, vec2(4.0, -8.0), vec2(-2.2, 8.5)) - 2.5).min(bar(0.0, -8.85, 6.6, 2.1)),
        8 => loop_at(-5.0, 6.0).min(loop_at(4.6, 6.4)),
        9 => {
            let lower = loop_at(4.1, 6.9).max(4.0 - p.y);
            loop_at(-4.0, 7.0).min(bar(4.05, 0.0, 2.5, 4.8)).min(lower)
        }
        _ => f32::MAX,
    }
}
