//! Conservative two-dimensional light bins for the shared local-light shader.
//!
//! The grid is fitted to the horizontal bounds of the selected light spheres, so it always covers every light
//! whatever the selection distance. A receiver outside it is beyond the reach of every light.
use blackbox_gfx::{LocalLight, MAX_LOCAL_LIGHTS};
use glam::Vec2;

/// Cells per side; must match `local_light_mask` in `local_lights.wgsl`.
const SIDE: i32 = 32;
/// Cells of the grid.
const CELLS: usize = (SIDE * SIDE) as usize;
/// Vectors of 128 light bits per cell.
const WORDS: usize = MAX_LOCAL_LIGHTS / 128;
/// The light bits of every cell: all cells' first 128 lights, then their next 128.
pub(super) type Masks = [[u32; 4]; CELLS * WORDS];
/// Smallest cell edge in metres, so clustered lights do not produce needlessly tiny cells.
const MIN_CELL: f32 = 4.0;

/// The world-space placement of the grid: its minimum corner and the edge of one square cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct GridFrame {
    pub origin: Vec2,
    pub cell: f32,
}

/// Fill `grid` with one bit per light per overlapped cell, and return where the grid lies.
pub(super) fn populate(grid: &mut Masks, spots: &[LocalLight], cars: &[blackbox_gfx::UnderbodyLight]) -> GridFrame {
    let lights = spots
        .iter()
        .map(|s| (s.position, s.range))
        .map(Some)
        // A car's second record only carries more of its shape.
        .chain(cars.iter().flat_map(|c| [Some((c.center, c.reach())), None]))
        .take(MAX_LOCAL_LIGHTS);
    let mut lo = Vec2::splat(f32::INFINITY);
    let mut hi = Vec2::splat(f32::NEG_INFINITY);
    for (center, range) in lights.clone().flatten() {
        let position = Vec2::new(center[0], center[1]);
        lo = lo.min(position - range);
        hi = hi.max(position + range);
    }
    if !lo.is_finite() || !hi.is_finite() {
        return GridFrame { origin: Vec2::ZERO, cell: MIN_CELL };
    }
    // A small margin keeps the far sphere edges inside the last cell after rounding.
    let cell = ((hi - lo).max_element() / SIDE as f32 * 1.001).max(MIN_CELL);
    let frame = GridFrame { origin: lo, cell };
    for (index, light) in lights.enumerate() {
        let Some((center, range)) = light else { continue };
        let position = Vec2::new(center[0], center[1]);
        let first = ((position - range - lo) / cell).floor().as_ivec2();
        let last = ((position + range - lo) / cell).floor().as_ivec2();
        // The bounding square's corner cells lie outside the circle. The margin covers the shader's rounding.
        let reach = (range + 0.01 * cell).powi(2);
        for y in first.y.max(0)..=last.y.min(SIDE - 1) {
            for x in first.x.max(0)..=last.x.min(SIDE - 1) {
                let near = lo + Vec2::new(x as f32, y as f32) * cell;
                if position.clamp(near, near + cell).distance_squared(position) > reach {
                    continue;
                }
                let cell = (y * SIDE + x) as usize + index / 128 * CELLS;
                grid[cell][index / 32 % 4] |= 1 << (index % 32);
            }
        }
    }
    frame
}

#[cfg(test)]
mod tests {
    use super::*;

    fn light(x: f32, y: f32, range: f32) -> LocalLight {
        LocalLight {
            position: [x, y, 0.0],
            direction: [0.0, 0.0, -1.0],
            casts_shadow: true,
            shadow_exclude: None,
            upper_plane: None,
            range,
            outer_cos: 0.2,
            inner_cos: 0.8,
            color: [1.0; 3],
        }
    }

    /// The cell a world point falls in, as the shader computes it; `None` outside the grid.
    fn cell_of(frame: GridFrame, at: Vec2) -> Option<usize> {
        let cell = ((at - frame.origin) / frame.cell).floor().as_ivec2();
        if cell.x < 0 || cell.y < 0 || cell.x >= SIDE || cell.y >= SIDE {
            return None;
        }
        Some((cell.y * SIDE + cell.x) as usize)
    }

    #[test]
    fn underbody_light_covers_the_whole_car_after_spots() {
        let mut grid = [[0; 4]; CELLS * WORDS];
        let car = blackbox_gfx::UnderbodyLight {
            center: [10.0, 0.0, 0.0],
            axis: [1.0, 0.0, 0.0],
            up: [0.0, 0.0, 1.0],
            half: [2.2, 0.9],
            clearance: 0.12,
            wheels: [[1.3, 0.85], [-1.3, 0.85]],
            wheel_radius: 0.33,
            gains: [1.0; 3],
            sweep: None,
            chase: None,
            color: [1.0; 3],
            ends: [1.0; 3],
        };
        assert!(car.valid());
        assert!(!blackbox_gfx::UnderbodyLight { half: [f32::NAN, 0.9], ..car }.valid());
        let frame = populate(&mut grid, &[light(0.0, 0.0, 1.0)], &[car]);
        for x in [6.4, 13.6] {
            assert_eq!(grid[cell_of(frame, Vec2::new(x, 0.0)).unwrap()][0], 2);
        }
    }

    #[test]
    fn bins_cover_spheres_across_cells_and_every_mask() {
        let mut grid = [[0; 4]; CELLS * WORDS];
        let mut lights = vec![light(0.0, 0.0, 1.0); 256];
        lights[255] = light(256.0, 256.0, 1.0);
        let frame = populate(&mut grid, &lights, &[]);
        assert_eq!(frame.origin, Vec2::splat(-1.0));
        let masks = |at: Vec2| {
            let cell = cell_of(frame, at).unwrap();
            [grid[cell], grid[cell + CELLS]]
        };
        assert_eq!(masks(Vec2::ZERO), [[u32::MAX; 4], [u32::MAX, u32::MAX, u32::MAX, u32::MAX >> 1]]);
        assert_eq!(masks(Vec2::splat(256.0)), [[0; 4], [0, 0, 0, 1 << 31]]);
        assert_eq!(masks(Vec2::new(128.0, 0.0)), [[0; 4]; 2]);
    }

    #[test]
    fn far_lights_stay_in_the_grid_and_outside_has_no_light() {
        // Lights up to 600 m away in every direction, beyond the former fixed 256 m half-width.
        let camera = Vec2::new(1000.0, -2000.0);
        let lights: Vec<_> = [(-600.0, 0.0), (600.0, 0.0), (0.0, -600.0), (0.0, 600.0), (420.0, 420.0)]
            .into_iter()
            .map(|(x, y)| light(camera.x + x, camera.y + y, 35.0))
            .collect();
        let mut grid = [[0; 4]; CELLS * WORDS];
        let frame = populate(&mut grid, &lights, &[]);
        for (index, l) in lights.iter().enumerate() {
            let at = Vec2::new(l.position[0], l.position[1]);
            for offset in [Vec2::ZERO, Vec2::X * 34.9, -Vec2::X * 34.9, Vec2::Y * 34.9, -Vec2::Y * 34.9] {
                let cell = cell_of(frame, at + offset).expect("every lit point is inside the grid");
                assert_ne!(grid[cell][index / 32] & (1 << (index % 32)), 0, "light {index} at {offset:?}");
            }
        }
        for outside in [camera + Vec2::new(-700.0, 0.0), camera + Vec2::new(0.0, 700.0)] {
            assert_eq!(cell_of(frame, outside), None, "a receiver beyond every light is outside the grid");
        }
    }

    #[test]
    fn no_lights_leave_an_empty_grid() {
        let mut grid = [[0; 4]; CELLS * WORDS];
        let frame = populate(&mut grid, &[], &[]);
        assert!(frame.cell > 0.0);
        assert!(grid.iter().all(|cell| *cell == [0; 4]));
    }
}
