//! The rows of the shared lighting uniform that tell the roads how to look (`Light` in `normal.wgsl`).

use blackbox_gfx::{MAX_ROAD_LOOKS, MAX_SHELTERED_ROADS, RoadLook, ShelteredRoad};

/// Rows of the lighting uniform before the looks.
const FIXED_ROWS: usize = 9;
/// Rows of one look: two of amounts, the join and its tint.
const LOOK_ROWS: usize = 4;
/// Rows before the sheltered roads: the last of them says how many there are and the circle that holds them all.
const SHELTER: usize = FIXED_ROWS + LOOK_ROWS * MAX_ROAD_LOOKS + 1;
/// Rows of one sheltered road: its ends with their depths, and its half width and height.
const SHELTER_ROWS: usize = 3;
/// Rows of the shared lighting uniform.
pub(super) const LIGHTING_ROWS: usize = SHELTER + SHELTER_ROWS * MAX_SHELTERED_ROADS;

/// The lighting uniform: its own rows, then those of the looks and of the sheltered roads.
pub(super) fn lighting_rows(
    fixed: [[f32; 4]; FIXED_ROWS],
    looks: &[RoadLook; MAX_ROAD_LOOKS],
    sheltered: &[ShelteredRoad],
) -> [[f32; 4]; LIGHTING_ROWS] {
    let mut rows = [[0.0; 4]; LIGHTING_ROWS];
    rows[..FIXED_ROWS].copy_from_slice(&fixed);
    for (look, out) in looks.iter().zip(rows[FIXED_ROWS..SHELTER - 1].as_chunks_mut::<LOOK_ROWS>().0) {
        let ([jx, jy, j0], [r, g, b]) = (look.join, look.join_tint);
        *out = [
            [look.tone, look.wheel_paths, look.paint_wear, look.stains],
            [look.skids, look.leaves, look.detail, look.brightness],
            [r, g, b, 0.0],
            [jx, jy, j0, 0.0],
        ];
    }
    for (road, out) in sheltered.iter().zip(rows[SHELTER..].as_chunks_mut::<SHELTER_ROWS>().0) {
        let [[ax, ay, az], [bx, by, bz]] = road.ends;
        let [a, b] = road.depths;
        *out = [[ax, ay, az, a], [bx, by, bz, b], [road.half_width, road.half_height, 0.0, 0.0]];
    }
    rows[SHELTER - 1] = circle(&sheltered[..sheltered.len().min(MAX_SHELTERED_ROADS)]);
    rows
}

/// How many roads there are, the middle of them on the map and how far they reach from it.
fn circle(roads: &[ShelteredRoad]) -> [f32; 4] {
    let ends = || roads.iter().flat_map(|road| road.ends);
    let bound = |axis: usize, pick: fn(f32, f32) -> f32| ends().map(|p| p[axis]).reduce(pick).unwrap_or(0.0);
    let [x, y] = [0, 1].map(|axis| (bound(axis, f32::min) + bound(axis, f32::max)) / 2.0);
    let reach = ends().map(|p| (p[0] - x).hypot(p[1] - y)).fold(0.0, f32::max);
    let widest = roads.iter().map(|road| road.half_width).fold(0.0, f32::max);
    [roads.len() as f32, x, y, reach + widest]
}

/// The road surface rows of the lighting uniform (`road_surface.wgsl`): the detail (strength, zero when off;
/// repeats per metre; fade distance; on), the paint (on; retroreflection) and the variation (strength, zero when off;
/// 1 / scale; flags: 1 wheel paths, 2 paint wear, 4 stains, 8 leaves; on). The paint row's third value is the markers.
pub(super) fn road_rows(options: &blackbox_gfx::RenderExperiments) -> [[f32; 4]; 3] {
    let detail = match options.road_detail && options.road_detail_strength > 0.0 {
        true => {
            [options.road_detail_strength, 1.0 / options.road_detail_scale.max(0.01), options.road_detail_distance, 1.0]
        }
        false => [0.0; 4],
    };
    let paint = match options.road_paint {
        true => [1.0, options.road_paint_retroreflection, f32::from(u8::from(options.road_paint_markers)), 0.0],
        false => [0.0; 4],
    };
    let variation = match options.road_variation && options.road_variation_strength > 0.0 {
        true => [
            options.road_variation_strength,
            1.0 / options.road_variation_scale.max(1.0),
            f32::from(
                u8::from(options.road_variation_wheel_paths)
                    + 2 * u8::from(options.road_variation_paint)
                    + 4 * u8::from(options.road_variation_stains)
                    + 8 * u8::from(options.road_variation_leaves),
            ),
            1.0,
        ],
        false => [0.0; 4],
    };
    [detail, paint, variation]
}
