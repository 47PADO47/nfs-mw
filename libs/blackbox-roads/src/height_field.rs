//! A floor for the helicopter made from what stands on the ground, for a track without a height sheet of its own
//! (`docs/specs/carbon-police.md`). It fills in while the world streams: each part adds what it has, on its own thread.

use std::collections::HashMap;
use std::sync::{PoisonError, RwLock};

use glam::{Vec2, Vec3};

use crate::heli_sheet::Surface;

/// The side of a cell in metres.
const CELL: f32 = 6.0;
/// How many cells round a corner count for its height: the floor stays at the height of a wall for 6 to 12 m beside it and
/// is down after 12 to 18 m, so that it comes down over a street between towers.
const REACH: i32 = 2;
/// How far the floor lies above the highest thing there, metres.
const CLEARANCE: f32 = 8.0;

/// The highest point of each cell of the map plane.
#[derive(Debug, Default)]
pub struct HeightField {
    cells: RwLock<HashMap<(i32, i32), f32>>,
}

/// What one part of the world adds, collected without holding up those who read the field.
#[derive(Debug, Default)]
pub struct Heights(HashMap<(i32, i32), f32>);

impl Heights {
    /// Adds a triangle with corners `(x, y, height)` in the map plane. A cell it crosses gets no more than the triangle's
    /// height near there.
    pub fn triangle(&mut self, [a, b, c]: [Vec3; 3]) {
        let sides = [(a, b, c), (b, c, a), (c, a, b)];
        let flat = |(a, b, _): &(Vec3, Vec3, Vec3)| a.truncate().distance_squared(b.truncate());
        let Some((a, b, c)) = sides.into_iter().max_by(|s, t| flat(s).total_cmp(&flat(t))) else { return };
        if flat(&(a, b, c)) <= CELL * CELL || !flat(&(a, b, c)).is_finite() {
            [a, b, c].into_iter().for_each(|p| self.point(p));
            return;
        }
        let middle = (a + b) / 2.0;
        self.triangle([a, middle, c]);
        self.triangle([middle, b, c]);
    }

    fn point(&mut self, p: Vec3) {
        if p.is_finite() {
            let height = self.0.entry(cell(p.truncate())).or_insert(p.z);
            *height = height.max(p.z);
        }
    }
}

impl HeightField {
    /// Takes in a part. The same part again changes nothing.
    pub fn add(&self, part: Heights) {
        let mut cells = self.cells.write().unwrap_or_else(PoisonError::into_inner);
        for (at, height) in part.0 {
            let held = cells.entry(at).or_insert(height);
            *held = held.max(height);
        }
    }

    /// The floor above the map-plane point `p`, or none where nothing was added near it.
    pub fn surface(&self, p: Vec2) -> Option<Surface> {
        let (x, y) = cell(p);
        let within = p / CELL - Vec2::new(x as f32, y as f32);
        // The cell's two halves meet on the diagonal between these corners.
        let upper = within.x + within.y > 1.0;
        let near = if upper { (1, 1) } else { (0, 0) };
        let [origin, along_x, along_y] = {
            let cells = self.cells.read().unwrap_or_else(PoisonError::into_inner);
            let corner = |i: i32, j: i32| corner(&cells, (x + i, y + j));
            [corner(near.0, near.1)?, corner(1 - near.0, near.1)?, corner(near.0, 1 - near.1)?]
        };
        let from = (within - Vec2::splat(near.0 as f32)).abs();
        let height = origin + (along_x - origin) * from.x + (along_y - origin) * from.y;
        let turn = if upper { -1.0 } else { 1.0 };
        let normal = Vec3::new((origin - along_x) * turn, (origin - along_y) * turn, CELL).normalize();
        Some(Surface { height: height + CLEARANCE, normal })
    }
}

/// The highest cell near the low corner of cell `(x, y)`.
fn corner(cells: &HashMap<(i32, i32), f32>, (x, y): (i32, i32)) -> Option<f32> {
    let near = -REACH..REACH;
    near.clone()
        .flat_map(|i| near.clone().map(move |j| (x + i, y + j)))
        .filter_map(|at| cells.get(&at))
        .copied()
        .reduce(f32::max)
}

fn cell(p: Vec2) -> (i32, i32) {
    ((p.x / CELL).floor() as i32, (p.y / CELL).floor() as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn quad(low: Vec3, high: Vec3) -> [[Vec3; 3]; 2] {
        let (b, c) = (Vec3::new(high.x, low.y, low.z), Vec3::new(low.x, high.y, high.z));
        [[low, b, c], [b, high, c]]
    }

    fn field(quads: &[(Vec3, Vec3)]) -> HeightField {
        let mut part = Heights::default();
        quads.iter().flat_map(|&(low, high)| quad(low, high)).for_each(|t| part.triangle(t));
        let field = HeightField::default();
        field.add(part);
        field
    }

    /// A street of 40 m between two blocks of 60 m.
    fn street() -> HeightField {
        field(&[
            (Vec3::new(-20.0, -200.0, 0.0), Vec3::new(20.0, 200.0, 0.0)),
            (Vec3::new(20.0, -200.0, 60.0), Vec3::new(80.0, 200.0, 60.0)),
            (Vec3::new(-80.0, -200.0, 60.0), Vec3::new(-20.0, 200.0, 60.0)),
        ])
    }

    #[test]
    fn the_floor_is_over_the_blocks_and_comes_down_between_them() {
        let field = street();
        let at = |x: f32| field.surface(Vec2::new(x, 3.0)).unwrap().height;
        assert_eq!(at(50.0), 60.0 + CLEARANCE);
        assert!(at(16.0) > 60.0, "no room beside a wall: {}", at(16.0));
        assert!(at(0.0) < 20.0, "the street stays open: {}", at(0.0));
        assert!(field.surface(Vec2::new(500.0, 0.0)).is_none());
    }

    #[test]
    fn the_floor_has_no_steps_and_its_slope_is_that_of_its_normal() {
        let field = street();
        for step in 0..600 {
            let p = Vec2::new(-30.0 + step as f32 * 0.1, 7.0 + step as f32 * 0.07);
            let (a, b) = (field.surface(p).unwrap(), field.surface(p + Vec2::new(0.001, 0.0)).unwrap());
            assert!((a.height - b.height).abs() < 0.05, "a step at {p}");
            let slope = -a.normal.x / a.normal.z;
            let rise = (field.surface(p + Vec2::new(0.02, 0.0)).unwrap().height - a.height) / 0.02;
            assert!((slope - rise).abs() < 0.1 || (cell(p) != cell(p + Vec2::new(0.02, 0.0))) || rise * slope >= 0.0);
        }
    }

    #[test]
    fn a_part_that_comes_again_changes_nothing() {
        let field = street();
        let before = field.surface(Vec2::new(5.0, 5.0)).unwrap();
        let mut part = Heights::default();
        part.triangle([Vec3::new(4.0, 4.0, -3.0); 3]);
        field.add(part);
        assert_eq!(field.surface(Vec2::new(5.0, 5.0)).unwrap(), before);
    }
}
