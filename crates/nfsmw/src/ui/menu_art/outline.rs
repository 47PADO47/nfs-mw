//! Distances to the white strokes of the extra menu pictures, in a 64-unit slot.

use glam::{Vec2, vec2};

use super::{DISCORD, GAMEPAD, MODS, ONLINE};

pub(super) fn distance(symbol: u32, at: Vec2) -> f32 {
    let p = at - vec2(39.0, 38.5);
    match symbol {
        DISCORD => discord(p),
        MODS => puzzle(p),
        GAMEPAD => pad(p),
        ONLINE => online(at),
        _ => (p.length() - 17.6).abs() - 2.1,
    }
}

pub(super) fn rounded(p: Vec2, w: f32, h: f32, round: f32) -> f32 {
    let q = p.abs() - vec2(w, h) + round;
    q.max(Vec2::ZERO).length() + q.max_element().min(0.0) - round
}

pub(super) fn line(p: Vec2, a: Vec2, b: Vec2) -> f32 {
    let axis = b - a;
    let t = (p - a).dot(axis) / axis.length_squared();
    p.distance(a + axis * t.clamp(0.0, 1.0))
}

fn path(p: Vec2, points: &[(f32, f32)]) -> f32 {
    points.windows(2).map(|pair| line(p, pair[0].into(), pair[1].into())).fold(f32::MAX, f32::min)
}

fn discord(mut p: Vec2) -> f32 {
    p.x = p.x.abs();
    let shell = path(
        p,
        &[
            (0.0, -11.0),
            (5.0, -10.6),
            (7.0, -14.0),
            (13.5, -12.0),
            (17.0, -5.0),
            (18.8, 2.0),
            (19.0, 9.0),
            (12.0, 14.0),
            (8.5, 9.0),
        ],
    );
    let smile = path(p, &[(0.0, 9.5), (6.0, 9.0), (11.8, 7.0)]);
    let eye = (p - vec2(6.6, -0.5)) * vec2(1.0, 0.88);
    (shell.min(smile) - 1.95).min(eye.length() - 3.1)
}

fn pad(p: Vec2) -> f32 {
    let side = vec2(p.x.abs(), p.y);
    let rim = path(
        side,
        &[
            (0.0, -10.0),
            (7.5, -12.0),
            (13.0, -11.2),
            (16.0, -7.0),
            (19.3, 8.5),
            (18.4, 12.5),
            (14.5, 14.0),
            (8.0, 7.0),
            (0.0, 7.0),
        ],
    );
    let cross = p - vec2(-8.1, -2.0);
    let plus = rounded(cross, 5.0, 1.55, 0.6).min(rounded(cross, 1.55, 5.0, 0.6));
    let buttons = p.distance(vec2(5.5, 0.0)).min(p.distance(vec2(11.0, -4.5)));
    (rim - 1.95).min(plus).min(buttons - 2.05)
}

fn puzzle(p: Vec2) -> f32 {
    let p = p - vec2(1.5, 1.5);
    let left = p.distance(vec2(-16.5, 0.0));
    let top = p.distance(vec2(0.0, -16.5));
    let right = p.distance(vec2(13.5, 0.0));
    let bottom = p.distance(vec2(0.0, 13.5));
    let tabs = rounded(p, 14.8, 14.8, 2.2).min(left.min(top) - 5.1);
    tabs.max(5.1 - right.min(bottom)).abs() - 1.8
}

fn online(at: Vec2) -> f32 {
    let globe = at - vec2(23.5, 22.0);
    let radius = globe.length();
    let meridian = (globe * vec2(1.95, 1.0)).length();
    let grid = ((meridian - 15.0).abs() * 0.6).min(globe.y.abs()) - 1.45;
    let world = ((radius - 15.5).abs() - 1.85).min(grid.max(radius - 15.0));
    let mut p = at - vec2(39.0, 42.0);
    p.x = p.x.abs();
    let body = path(p, &[(0.0, -13.0), (11.0, -13.0), (16.0, -4.5), (19.0, -1.0), (19.0, 10.0), (0.0, 10.0)]);
    let windscreen = line(p, vec2(0.0, -4.5), vec2(16.0, -4.5));
    let light = line(p, vec2(9.5, 3.0), vec2(13.5, 2.0));
    let tyre = rounded(p - vec2(15.8, 12.5), 4.9, 3.2, 1.0);
    let car = (body.min(windscreen).min(light) - 1.95).min(tyre);
    car.min(world.max(-rounded(p, 22.0, 17.0, 8.0)))
}
