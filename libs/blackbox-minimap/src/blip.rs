//! Where another object (a cop, a racer, an event icon) is drawn on the minimap. Spec: `docs/specs/hud-minimap.md` section 7.

use crate::projection::bearing_degrees;
use crate::view::{Orientation, View};

/// The width of the city's picture on the HUD, in HUD units. The distances below are parts of it; a wider picture has
/// more tiles of the same size, and the circle over it stays as it is.
const CITY: f32 = 1024.0;
/// An element within this distance of the player is drawn where it is; farther ones are pinned to the edge of the
/// circle.
const EDGE: f32 = 0.06;
/// Beyond this distance an element starts to fade; at `GONE` it has faded out.
const FADE_FROM: f32 = 0.125;
const GONE: f32 = 0.23;
/// `1 / (GONE - FADE_FROM)`: the game's constant, 9.5238.
const FADE_SLOPE: f32 = 9.523_81;

/// The minimap's radius in world metres: an element nearer the player than this, on a picture `width` metres wide drawn
/// at `zoom`, is drawn where it is; a farther one is pinned to the circle's edge.
pub fn inside_radius(width: f32, zoom: f32) -> f32 {
    EDGE * width / zoom
}

/// The opacity of a pinned blip on another map shape. Measure distance in radii along its ray.
pub fn rim_alpha(radii: f32) -> f32 {
    distance_alpha(radii * EDGE)
}

fn distance_alpha(distance: f32) -> f32 {
    if distance > GONE {
        return 0.0;
    }
    (1.0 - (distance - FADE_FROM) * FADE_SLOPE).clamp(0.0, 1.0)
}

/// What to do with the element's object.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blip {
    /// Where its centre goes, in HUD units from the centre of the minimap, y down.
    pub offset: [f32; 2],
    /// Its rotation, degrees, clockwise on the screen.
    pub rotation: f32,
    /// Its opacity, 0..1.
    pub alpha: f32,
    /// Whether the element's own place is inside the circle: `false` when it is pinned to the edge or hidden.
    pub inside: bool,
}

/// Places an element at `map` (its place on the picture, `Calibration::to_map`) pointing along `direction`
/// (world x, y). `picture_width` is the width of the whole picture on the HUD (1024 for the city's). `pulse` keeps it opaque at
/// the edge (the selected GPS icon). An element is always shown: one outside the circle is pinned to its edge
/// and fades out between 0.125 and 0.23 widths of the city's picture from the player (alpha 0 beyond).
pub fn place(
    view: &View,
    orientation: Orientation,
    map: [f32; 2],
    direction: [f32; 2],
    pulse: bool,
    picture_width: f32,
) -> Blip {
    let turn = view.picture_turn(orientation);
    let (sin, cos) = turn.to_radians().sin_cos();
    let zoom = view.zoom * (picture_width / CITY);
    let e = [(map[0] - view.player[0]) * zoom, (map[1] - view.player[1]) * zoom];
    let mut r = [e[0] * cos + e[1] * sin, e[1] * cos - e[0] * sin];
    let distance = (r[0] * r[0] + r[1] * r[1]).sqrt();
    let inside = distance <= EDGE;
    if distance > EDGE {
        let scale = EDGE / distance;
        r = [r[0] * scale, r[1] * scale];
    }
    Blip {
        offset: [r[0] * CITY, r[1] * CITY],
        rotation: bearing_degrees(direction) - turn,
        alpha: if pulse { 1.0 } else { distance_alpha(distance) },
        inside,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::projection::Calibration;
    use crate::view::Grid;

    const GRID: Grid = Grid { tiles_per_side: 8, tile_size: 128.0 };
    // 1 m = 1/8000 of the picture.
    const MAP: Calibration = Calibration { origin: [0.0, 0.0], width: 8000.0 };

    fn at(x: f32, y: f32) -> [f32; 2] {
        MAP.to_map([x, y])
    }

    fn view(heading: [f32; 2]) -> View {
        View::new(GRID, &MAP, [4000.0, 4000.0], heading, 1.0)
    }

    #[test]
    fn the_inside_radius_is_where_an_element_stops_being_pinned() {
        let radius = inside_radius(MAP.width, 1.0);
        assert!((radius - 480.0).abs() < 1e-3, "{radius}");
        let v = view([0.0, 1.0]);
        let inside = place(&v, Orientation::North, at(4000.0 + radius - 1.0, 4000.0), [0.0, 1.0], false, 1024.0);
        let outside = place(&v, Orientation::North, at(4000.0 + radius + 1.0, 4000.0), [0.0, 1.0], false, 1024.0);
        assert!(inside.inside && !outside.inside);
    }

    #[test]
    fn a_picture_of_more_tiles_pins_at_the_same_circle() {
        // 11 tiles a side of the same 1000 m as the city's 8.
        let map = Calibration { origin: [0.0, 0.0], width: 11_000.0 };
        let v = View::new(Grid { tiles_per_side: 11, tile_size: 128.0 }, &map, [4000.0, 4000.0], [0.0, 1.0], 1.0);
        let wide = |x: f32| place(&v, Orientation::North, map.to_map([x, 4000.0]), [0.0, 1.0], false, 11.0 * 128.0);
        let city = |x: f32| place(&view([0.0, 1.0]), Orientation::North, at(x, 4000.0), [0.0, 1.0], false, 1024.0);
        for x in [4200.0, 4600.0, 5250.0, 6000.0] {
            let (a, b) = (wide(x), city(x));
            assert!((a.offset[0] - b.offset[0]).abs() < 0.01 && (a.alpha - b.alpha).abs() < 1e-3, "{x}: {a:?} {b:?}");
            assert_eq!(a.inside, b.inside, "{x}");
        }
    }

    #[test]
    fn something_inside_the_circle_is_where_it_is() {
        let v = view([0.0, 1.0]);
        // 200 m east and 100 m north of the player: 0.025 and 0.0125 of the picture, 25.6 and 12.8 HUD units
        // at 1024 units across; north is up, so y is negative.
        let b = place(&v, Orientation::North, at(4200.0, 4100.0), [0.0, 1.0], false, 1024.0);
        assert!((b.offset[0] - 25.6).abs() < 0.01 && (b.offset[1] + 12.8).abs() < 0.01, "{b:?}");
        assert_eq!(b.alpha, 1.0);
        assert!(b.rotation.abs() < 1e-3, "pointing north on a north-up picture");
    }

    #[test]
    fn the_rotation_is_relative_to_the_picture() {
        let v = view([1.0, 0.0]);
        let east = [1.0, 0.0];
        let north_up = place(&v, Orientation::North, at(4100.0, 4000.0), east, false, 1024.0);
        assert!((north_up.rotation - 90.0).abs() < 1e-3);
        // With the picture turned to the heading, an object pointing the same way points up.
        let heading_up = place(&v, Orientation::Heading, at(4100.0, 4000.0), east, false, 1024.0);
        assert!(heading_up.rotation.abs() < 1e-3, "{}", heading_up.rotation);
        // And what lies ahead of the car is up the screen.
        assert!(heading_up.offset[0].abs() < 1e-3 && heading_up.offset[1] < 0.0, "{heading_up:?}");
    }

    #[test]
    fn far_elements_are_pinned_to_the_circle_and_fade() {
        let v = view([0.0, 1.0]);
        // 600 m away east = 0.075 of the picture: pinned at 0.06, still opaque.
        let b = place(&v, Orientation::North, at(4600.0, 4000.0), [0.0, 1.0], false, 1024.0);
        assert!((b.offset[0] - 0.06 * 1024.0).abs() < 0.01 && b.offset[1].abs() < 0.01, "{b:?}");
        assert_eq!(b.alpha, 1.0);
        // 1250 m = 0.15625: half way into the fade (0.03125 past 0.125 -> 1 - 0.2976).
        let b = place(&v, Orientation::North, at(5250.0, 4000.0), [0.0, 1.0], false, 1024.0);
        assert!((b.alpha - (1.0 - 0.03125 * 9.52381)).abs() < 1e-3, "{}", b.alpha);
        assert!((rim_alpha(1250.0 / inside_radius(MAP.width, 1.0)) - b.alpha).abs() < 1e-5);
        assert_eq!(rim_alpha(1.0), 1.0);
        assert_eq!(rim_alpha(4.0), 0.0);
        // 2000 m = 0.25: gone, unless it pulses.
        let gone = place(&v, Orientation::North, at(6000.0, 4000.0), [0.0, 1.0], false, 1024.0);
        assert_eq!(gone.alpha, 0.0);
        let pulse = place(&v, Orientation::North, at(6000.0, 4000.0), [0.0, 1.0], true, 1024.0);
        assert_eq!(pulse.alpha, 1.0);
    }
}
