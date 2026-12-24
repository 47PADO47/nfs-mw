//! The rows of the shared lighting uniform that tell the roads how to look (`Light` in `normal.wgsl`).

use blackbox_gfx::{MAX_ROAD_LOOKS, RoadLook};

/// Rows of the lighting uniform before the looks.
const FIXED_ROWS: usize = 9;
/// Rows of one look: two of amounts, the join and its tint.
const LOOK_ROWS: usize = 4;
/// Rows of the shared lighting uniform.
pub(super) const LIGHTING_ROWS: usize = FIXED_ROWS + LOOK_ROWS * MAX_ROAD_LOOKS;

/// The lighting uniform: its own rows, then those of the looks.
pub(super) fn with_looks(
    fixed: [[f32; 4]; FIXED_ROWS],
    looks: &[RoadLook; MAX_ROAD_LOOKS],
) -> [[f32; 4]; LIGHTING_ROWS] {
    let mut rows = [[0.0; 4]; LIGHTING_ROWS];
    rows[..FIXED_ROWS].copy_from_slice(&fixed);
    for (look, out) in looks.iter().zip(rows[FIXED_ROWS..].as_chunks_mut::<LOOK_ROWS>().0) {
        let ([jx, jy, j0], [r, g, b]) = (look.join, look.join_tint);
        *out = [
            [look.tone, look.wheel_paths, look.paint_wear, look.stains],
            [look.skids, look.leaves, look.detail, look.brightness],
            [r, g, b, 0.0],
            [jx, jy, j0, 0.0],
        ];
    }
    rows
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
