//! The outside of a car as the rain sees it: a height map from above, and the edges the air leaves the body at.
use glam::Vec3;
use nfsmw_data::car::{CarModel, slot};

const CELL: f32 = 0.05;
/// A car of more cells than this along one side is not a car; nothing is built for it.
const MAX_CELLS: usize = 400;

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Point {
    pub at: Vec3,
    pub normal: Vec3,
}

#[derive(Debug, Default)]
pub(super) struct Surface {
    /// The highest point of each cell that something of the body covers.
    pub top: Vec<Point>,
    /// Per column across the car: where the roof ends, and where the body does.
    pub edges: Vec<Vec3>,
}

impl Surface {
    /// The horizontal area rain falls on, in square metres.
    pub fn area(&self) -> f32 {
        self.top.len() as f32 * CELL * CELL
    }

    pub fn of(model: &CarModel, scale: f32) -> Self {
        Self::of_triangles(&triangles(model, scale))
    }

    fn of_triangles(triangles: &[[Point; 3]]) -> Self {
        let points = || triangles.iter().flatten().map(|point| point.at);
        let low = points().fold(Vec3::INFINITY, Vec3::min);
        let high = points().fold(Vec3::NEG_INFINITY, Vec3::max);
        let size = high - low;
        if !size.is_finite() || size.min_element() < 0.0 {
            return Self::default();
        }
        let [columns, rows] = [size.x, size.y].map(|length| (length / CELL) as usize + 1);
        if columns > MAX_CELLS || rows > MAX_CELLS {
            return Self::default();
        }
        let mut cells: Vec<Option<Point>> = vec![None; columns * rows];
        for triangle in triangles {
            cover(triangle, low, [columns, rows], &mut cells);
        }
        let edges = (0..rows).flat_map(|row| edges(&cells[row * columns..][..columns], low.z)).collect();
        Self { top: cells.into_iter().flatten().collect(), edges }
    }
}

/// Whether the part in `slot` belongs to the outside of the body.
fn outside(part: usize) -> bool {
    part != slot::DRIVER
        && part != slot::LICENSE_PLATE
        && !slot::DAMAGE0.contains(&part)
        && !slot::DECAL_MODELS.contains(&part)
}

fn triangles(model: &CarModel, scale: f32) -> Vec<[Point; 3]> {
    let mut out = Vec::new();
    for placement in model.placements.iter().filter(|p| p.corner.is_none() && outside(p.slot)) {
        let Some(solid) = model.solids.get(&placement.solid) else {
            continue;
        };
        let point = |index: u32| {
            let vertex = solid.vertices.get(index as usize)?;
            let at = placement.transform.transform_point3(Vec3::from_array(vertex.position)) * scale;
            let normal = placement.transform.transform_vector3(Vec3::from_array(vertex.normal)).normalize_or_zero();
            Some(Point { at, normal })
        };
        for group in &solid.groups {
            let first = group.first_index as usize;
            let indices = solid.indices.get(first..first + group.num_indices as usize).unwrap_or_default();
            out.extend(indices.as_chunks::<3>().0.iter().filter_map(|corner| {
                let corner = |i: usize| point(u32::from(corner[i]) + group.base_vertex);
                Some([corner(0)?, corner(1)?, corner(2)?])
            }));
        }
    }
    out
}

/// Write the cells whose middle lies under `triangle`, where it is the highest so far.
fn cover(triangle: &[Point; 3], low: Vec3, [columns, rows]: [usize; 2], cells: &mut [Option<Point>]) {
    let [a, b, c] = triangle.map(|point| ((point.at - low) / CELL).truncate());
    let area = (b - a).perp_dot(c - a);
    if area.abs() < 1e-6 {
        return;
    }
    let least = a.min(b).min(c).max(glam::Vec2::ZERO);
    let most = a.max(b).max(c);
    for row in least.y as usize..=(most.y as usize).min(rows - 1) {
        for column in least.x as usize..=(most.x as usize).min(columns - 1) {
            let middle = glam::vec2(column as f32 + 0.5, row as f32 + 0.5);
            let u = (middle - a).perp_dot(c - a) / area;
            let v = (b - a).perp_dot(middle - a) / area;
            if u < 0.0 || v < 0.0 || u + v > 1.0 {
                continue;
            }
            let mix =
                |f: fn(&Point) -> Vec3| f(&triangle[0]) * (1.0 - u - v) + f(&triangle[1]) * u + f(&triangle[2]) * v;
            let at = mix(|point| point.at);
            let cell = &mut cells[row * columns + column];
            if cell.is_none_or(|top| top.at.z < at.z) {
                // The upper side is the wet one, whichever way the panel is wound.
                let normal = mix(|point| point.normal).normalize_or(Vec3::Z);
                *cell = Some(Point { at, normal: if normal.z < 0.0 { -normal } else { normal } });
            }
        }
    }
}

/// The rear end of the highest part and of the body in one lengthwise row of cells, which starts at the rear.
fn edges(row: &[Option<Point>], floor: f32) -> impl Iterator<Item = Vec3> + use<> {
    let tops = || row.iter().flatten().map(|point| point.at);
    let height = tops().fold(floor, |height, at| height.max(at.z)) - floor;
    let above = |share: f32| tops().find(|at| at.z - floor > height * share);
    let roof = above(0.94);
    let body = above(0.55).filter(|body| roof.is_none_or(|roof| roof.x - body.x > 0.25));
    roof.into_iter().chain(body)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slab(x: [f32; 2], z: f32) -> [[Point; 3]; 2] {
        let point = |x: f32, y: f32| Point { at: Vec3::new(x, y, z), normal: Vec3::NEG_Z };
        let [a, b, c, d] = [point(x[0], -0.9), point(x[1], -0.9), point(x[1], 0.9), point(x[0], 0.9)];
        [[a, b, c], [a, c, d]]
    }

    #[test]
    fn rain_lands_on_the_highest_panel_and_the_air_leaves_at_the_rear() {
        let car: Vec<_> = [slab([-2.0, 2.0], 0.1), slab([-2.0, 2.0], 0.9), slab([-0.8, 0.6], 1.3)].concat();
        let surface = Surface::of_triangles(&car);
        assert!((surface.area() - 4.0 * 1.8).abs() < 0.3, "{}", surface.area());
        assert!(surface.top.iter().all(|point| point.at.z > 0.89 && point.normal == Vec3::Z));
        assert!(surface.edges.iter().any(|at| at.z > 1.29 && (at.x + 0.8).abs() < 0.06), "the roof's rear edge");
        assert!(surface.edges.iter().any(|at| at.z < 0.91 && (at.x + 2.0).abs() < 0.06), "the boot's rear edge");
        assert!(surface.edges.iter().all(|at| at.x < 0.0));
    }

    #[test]
    fn a_car_without_a_model_has_no_surface() {
        let surface = Surface::of_triangles(&[]);
        assert!(surface.top.is_empty() && surface.edges.is_empty());
    }
}
