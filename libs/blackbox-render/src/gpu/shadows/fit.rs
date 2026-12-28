//! Stable enclosing spheres and local-pivot texel snapping; no image history.

use blackbox_gfx::{FrameParams, Projection, RenderExperiments};
use glam::{Mat4, Vec3};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct Params {
    pub matrices: [[f32; 16]; 4],
    pub splits: [f32; 4],
    pub options: [f32; 4],
    pub camera: [f32; 4],
    pub forward: [f32; 4],
    pub sun: [f32; 4],
    pub texels: [f32; 4],
    pub depth_spans: [f32; 4],
    pub softness: [f32; 4],
    pub contact: [f32; 4],
    pub ambient: [f32; 4],
    pub environment: [f32; 4],
    pub world: [f32; 4],
    pub debug: [f32; 4],
    pub projected: [f32; 4],
    pub resolutions: [f32; 4],
    pub cloud: [f32; 4],
    pub world_light: [[f32; 4]; 9],
}

/// Snap step per cascade in texels. Coarser steps move the map origin by at most half a step, which
/// stays inside the fit's guard band.
const SNAP_TEXELS: [f32; 4] = [1.0, 2.0, 4.0, 4.0];

pub(super) struct Fit {
    pub params: Params,
    pub count: usize,
}

#[cfg(test)]
fn fit(frame: &FrameParams, settings: RenderExperiments, casters: &[(usize, Vec3, f32)]) -> Option<Fit> {
    fit_with_grid(frame, settings, casters, &mut super::grid::Grid::default(), false)
}

fn wide_end(settings: RenderExperiments) -> f32 {
    settings.shadow_distance * if settings.near_shadow_focus { 0.32 } else { 0.42 }
}

/// Size the fallback using the configured reach, without reallocating on zoom, camera
/// shake or a temporarily incomplete TLAS. Keep both maps and all casters: thin
/// surfaces, blended draws, reflection captures and streaming gaps still use them.
pub(super) fn raster_budget(mut settings: RenderExperiments, rt_active: bool) -> RenderExperiments {
    if !rt_active
        || !settings.ray_shadow_atlas_budget
        || !settings.wide_shadow_detail
        || settings.shadow_projection.is_some()
        || settings.lighting_debug != blackbox_gfx::LightingDebug::Off
    {
        return settings;
    }
    // RT has full weight through 80% of its radial range. Reserve a 50% margin
    // over the second split's axial depth for off-axis receivers. Wider corners
    // can still blend to raster, so retain at least 2K and never go below the far maps.
    if settings.ray_shadow_range * 0.8 < wide_end(settings) * 1.5 {
        return settings;
    }
    let floor = settings.shadow_resolution.max(2048);
    if settings.shadow_detail_resolution > floor {
        settings.shadow_detail_resolution = (settings.shadow_detail_resolution / 2).max(floor);
    }
    settings
}

pub(super) fn fit_with_grid(
    frame: &FrameParams,
    settings: RenderExperiments,
    casters: &[(usize, Vec3, f32)],
    grid: &mut super::grid::Grid,
    stagger: bool,
) -> Option<Fit> {
    let Projection::PerspectiveInfiniteReverse { fov_y, aspect, near } = frame.projection else { return None };
    let settings = settings.sanitized();
    let inverse = frame.view.inverse();
    let forward = inverse.transform_vector3(Vec3::NEG_Z).normalize_or_zero();
    let sun = (-frame.light_dir).try_normalize().unwrap_or(Vec3::Z);
    let far_sun = match stagger {
        true => -super::stagger::quantized_light(-sun),
        false => sun,
    };
    let mut light_rotation = light_basis(sun);
    let rebase = grid.follow(frame.camera_position);
    let mut light_bounds = std::mem::take(&mut grid.light_bounds);
    let project_bounds = |rotation: Mat4, bounds: &mut Vec<(Vec3, f32)>| {
        bounds.clear();
        bounds.extend(casters.iter().map(|&(_, p, r)| (rotation.transform_point3(p), r)));
    };
    project_bounds(light_rotation, &mut light_bounds);
    let distance = settings.shadow_distance;
    let near_share = match settings.near_shadow_focus {
        true => 0.04,
        false => 0.08,
    };
    let mut splits = [distance * near_share, distance * 0.28, distance, settings.caster_distance()];
    let mut resolutions = [settings.shadow_resolution as f32; 4];
    let mut overlap = 0.8;
    if settings.wide_shadow_detail {
        splits = [distance * near_share * 2.0, wide_end(settings), distance, settings.caster_distance()];
        resolutions[..2].fill(settings.shadow_detail_resolution as f32);
        overlap = 0.65;
    }
    let count = match settings.far_shadows {
        true => 4,
        false => 3,
    };
    let mut matrices = [Mat4::IDENTITY.to_cols_array(); 4];
    let tangent = (fov_y * 0.5).tan();
    let mut texels = [0.0; 4];
    let mut depth_spans = [0.0; 4];
    for i in 0..count {
        // Only the farther cascades reuse maps across small changes in sun angle.
        if i == 1 && far_sun != sun {
            light_rotation = light_basis(far_sun);
            project_bounds(light_rotation, &mut light_bounds);
        }
        let start = match i {
            0 => near,
            _ => splits[i - 1] * overlap,
        };
        let end = splits[i];
        // Minimum enclosing sphere of the symmetric near/far rectangles, independent of orientation.
        let k = tangent.powi(2) * (1.0 + aspect * aspect);
        let center_z = ((start + end) * (1.0 + k) * 0.5).min(end);
        let center_view = Vec3::new(0.0, 0.0, -center_z);
        let radius = (end * end * k + (end - center_z).powi(2)).sqrt();
        let radius = (radius * 16.0).ceil() / 16.0;
        // Include half-texel snapping and the largest blocker/filter footprint at the map boundary.
        let size = resolutions[i];
        let radius = radius * size / (size - 32.0);
        let center = inverse.transform_point3(center_view);
        let texel = 2.0 * radius / size;
        // Far cascades snap to coarser steps (still whole texels), so their matrices stay bit-identical
        // across many frames of camera motion and the static-depth cache can hit.
        let snapped = grid.snap(light_rotation, center, texel * SNAP_TEXELS[i], i, rebase);
        // Preserve stable XY density; expand only depth for upstream resident casters.
        let margin = radius + 180.0;
        let (bottom, top) = depth_bounds(snapped, radius, margin, &light_bounds);
        let depth = top - bottom;
        texels[i] = texel;
        depth_spans[i] = depth;
        // Construct from the fixed rotation directly: subtracting eye - sun at
        // city-sized coordinates would lose direction precision and rotate the grid.
        let view = Mat4::from_translation(Vec3::new(-snapped.x, -snapped.y, -top - 0.1)) * light_rotation;
        let projection =
            glam::camera::rh::proj::directx::orthographic(-radius, radius, -radius, radius, 0.1, depth + 0.1);
        matrices[i] = (projection * view).to_cols_array();
    }
    grid.light_bounds = light_bounds;
    Some(Fit {
        params: Params {
            matrices,
            splits,
            options: [
                u8::from(settings.sun_shadows) as f32,
                settings.shadow_resolution as f32,
                settings.shadow_filter,
                u8::from(settings.clearcoat) as f32,
            ],
            camera: frame.camera_position.extend(count as f32).to_array(),
            forward: forward.extend(0.0).to_array(),
            sun: far_sun.extend(0.0).to_array(),
            texels,
            depth_spans,
            softness: [
                settings.sun_angle.to_radians().tan(),
                u8::from(settings.soft_shadows) as f32,
                u8::from(settings.dense_shadow_filter) as f32,
                u8::from(settings.wide_shadow_detail) as f32,
            ],
            contact: [0.0; 4],
            ambient: [0.0; 4],
            environment: [0.0; 4],
            world: [0.0; 4],
            debug: [0.0; 4],
            projected: [0.0; 4],
            resolutions,
            cloud: [0.0; 4],
            world_light: [[0.0; 4]; 9],
        },
        count,
    })
}

fn light_basis(sun: Vec3) -> Mat4 {
    // Keep one continuous daylight basis through the old .95 zenith switch.
    // This shortest rotation of the world XY axes is singular only at the nadir.
    let up = match sun.z < -0.9999 {
        true => Vec3::NEG_Y,
        false => Vec3::new(-sun.x * sun.y / (1.0 + sun.z), 1.0 - sun.y * sun.y / (1.0 + sun.z), -sun.y),
    };
    glam::camera::rh::view::look_at_mat4(Vec3::ZERO, -sun, up)
}

fn depth_bounds(center: Vec3, radius: f32, margin: f32, casters: &[(Vec3, f32)]) -> (f32, f32) {
    let mut top = center.z + margin;
    for &(p, caster_radius) in casters {
        if (p.x - center.x).abs() > radius + caster_radius || (p.y - center.y).abs() > radius + caster_radius {
            continue;
        }
        top = top.max(p.z + caster_radius + 1.0);
    }
    // Quantise world depth, independently of frame time and candidate iteration order.
    (((center.z - margin) / 16.0).floor() * 16.0, (top / 16.0).ceil() * 16.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rt_atlas_budget_preserves_rays_far_maps_and_fallback_coverage() {
        let options = RenderExperiments {
            sun_shadows: true,
            ray_sun_shadows: true,
            ray_shadow_samples: 8,
            ray_shadow_range: 210.0,
            shadow_distance: 255.0,
            wide_shadow_detail: true,
            shadow_resolution: 2048,
            shadow_detail_resolution: 4096,
            far_shadows: true,
            ..Default::default()
        };
        let reduced = raster_budget(options, true);
        assert_eq!(reduced, RenderExperiments { shadow_detail_resolution: 2048, ..options });
        let camera = frame(Vec3::Z);
        let full = fit(&camera, options, &[]).unwrap();
        let fallback = fit(&camera, reduced, &[]).unwrap();
        assert_eq!(full.params.splits, fallback.params.splits);
        assert_eq!(fallback.params.resolutions, [2048.0; 4]);
        assert_eq!(&full.params.matrices[2..], &fallback.params.matrices[2..]);
        assert_eq!(raster_budget(options, false), options);
        for keep in [
            RenderExperiments { ray_shadow_atlas_budget: false, ..options },
            RenderExperiments { ray_shadow_range: 170.0, ..options },
            RenderExperiments { wide_shadow_detail: false, ..options },
            RenderExperiments { shadow_resolution: 4096, ..options },
            RenderExperiments { lighting_debug: blackbox_gfx::LightingDebug::Cascades, ..options },
            reduced,
        ] {
            assert_eq!(raster_budget(keep, true), keep);
        }
        let large = RenderExperiments { shadow_detail_resolution: 8192, ..options };
        assert_eq!(raster_budget(large, true).shadow_detail_resolution, 4096);
    }

    fn frame(sun: Vec3) -> FrameParams {
        let eye = Vec3::new(3.0, -8.0, 4.0);
        FrameParams {
            view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Z),
            projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 1.5, near: 0.1 },
            camera_position: eye,
            light_dir: -sun,
            clear_color: [0.0; 3],
            fog: None,
            scattering: None,
            surface_light: None,
            camera_cut: false,

            shadow_tuning: None,
        }
    }

    #[test]
    fn upstream_depth_expansion_preserves_xy_resolution_and_ignores_unrelated_casters() {
        let sun = Vec3::new(0.0, -0.98, 0.2).normalize();
        let frame = frame(sun);
        let settings = RenderExperiments::default();
        let before = fit(&frame, settings, &[]).unwrap();
        let casters = [(0, sun * 240.0, 3.0), (1, Vec3::splat(10000.0), 1.0)];
        let after = fit(&frame, settings, &casters).unwrap();
        let isolated = fit(&frame, settings, &casters[..1]).unwrap();
        assert_eq!(after.params.matrices, isolated.params.matrices, "unrelated scenery cannot inflate depth");
        assert_eq!(before.params.texels, after.params.texels, "extra depth must not dilute XY density");
        let a = Mat4::from_cols_array(&before.params.matrices[0]);
        let b = Mat4::from_cols_array(&after.params.matrices[0]);
        assert!(a.transform_point3(casters[0].1).z < 0.0, "old slab excludes upstream caster");
        assert!((0.0..=1.0).contains(&b.transform_point3(casters[0].1).z));
        for point in [Vec3::ZERO, Vec3::X * 5.0, Vec3::Y * 5.0] {
            assert!((a.transform_point3(point).truncate() - b.transform_point3(point).truncate()).length() < 1e-5);
        }
        assert_eq!(after.params.matrices, fit(&frame, settings, &[casters[1], casters[0]]).unwrap().params.matrices);
    }

    #[test]
    fn daylight_basis_is_continuous_through_the_former_zenith_switch() {
        let settings = RenderExperiments::default();
        let coordinates = [0.94999_f32, 0.95001].map(|z| {
            let fit = fit(&frame(Vec3::new((1.0 - z * z).sqrt(), 0.0, z)), settings, &[]).unwrap();
            Mat4::from_cols_array(&fit.params.matrices[0]).transform_point3(Vec3::new(1.0, 2.0, 0.0))
        });
        assert!(
            (coordinates[0].truncate() - coordinates[1].truncate()).length() < 0.005,
            "sun motion must not rotate the texel grid by ninety degrees"
        );
    }

    #[test]
    fn snapping_stabilizes_lateral_subtexel_movement() {
        let mut frame = FrameParams {
            view: glam::camera::rh::view::look_at_mat4(Vec3::new(0.0, -10.0, 3.0), Vec3::ZERO, Vec3::Z),
            projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 1.5, near: 0.1 },
            camera_position: Vec3::new(0.0, -10.0, 3.0),
            light_dir: Vec3::NEG_Z,
            clear_color: [0.0; 3],
            fog: None,
            scattering: None,
            surface_light: None,
            camera_cut: false,
            shadow_tuning: None,
        };
        let before = fit(&frame, RenderExperiments::default(), &[]).unwrap();
        frame.view *= Mat4::from_translation(Vec3::new(-0.00001, 0.0, 0.0));
        let after = fit(&frame, RenderExperiments::default(), &[]).unwrap();
        assert_eq!(before.params.matrices, after.params.matrices);
        let far =
            fit(&frame, RenderExperiments { far_shadows: true, sun_shadows: true, ..Default::default() }, &[]).unwrap();
        assert_eq!(far.count, 4);
        assert_eq!(far.params.splits[3], 480.0);
    }

    #[test]
    fn scheduled_fit_tracks_small_sun_motion_only_in_the_nearest_cascade() {
        let settings = RenderExperiments { sun_shadows: true, far_shadows: true, ..Default::default() };
        let mut grid = super::super::grid::Grid::default();
        let casters = [(0, Vec3::new(0.0, 0.0, 12.0), 2.0)];
        let mut previous: Option<[[f32; 16]; 4]> = None;
        for step in 0..5 {
            let angle = (45.0 + step as f32 * 0.005).to_radians();
            let input = frame(Vec3::new(angle.cos(), 0.0, angle.sin()));
            let near = fit(&input, settings, &casters).unwrap().params.matrices[0];
            let scheduled = fit_with_grid(&input, settings, &casters, &mut grid, true).unwrap().params.matrices;
            assert_eq!(scheduled[0], near);
            if let Some(last) = previous {
                assert_ne!(scheduled[0], last[0]);
                assert_eq!(scheduled[1..], last[1..]);
            }
            previous = Some(scheduled);
        }
    }

    #[test]
    fn wide_detail_combines_tight_focus_and_retains_distant_coverage() {
        let settings = RenderExperiments {
            sun_shadows: true,
            far_shadows: true,
            shadow_distance: 320.0,
            wide_shadow_detail: true,
            near_shadow_focus: true,
            shadow_resolution: 4096,
            shadow_detail_resolution: 8192,
            ..Default::default()
        };
        let fit = fit(&frame(Vec3::new(0.3, -0.2, 1.0)), settings, &[]).unwrap();
        assert_eq!(fit.params.resolutions, [8192.0, 8192.0, 4096.0, 4096.0]);
        assert!((fit.params.splits[0] * 0.65 - 16.64).abs() < 0.001);
        assert!((fit.params.splits[1] - 102.4).abs() < 0.001);
        assert_eq!(fit.params.splits[3], 960.0);
        assert!(fit.params.texels[1] / fit.params.texels[0] < 4.1, "avoid the focused layout's sevenfold density step");
    }

    #[test]
    fn camera_frusta_remain_inside_the_filter_guard_band() {
        let eye = Vec3::new(3.0, -10.0, 5.0);
        for aspect in [1.5, 2.0] {
            let frame = FrameParams {
                view: glam::camera::rh::view::look_at_mat4(eye, Vec3::ZERO, Vec3::Z),
                projection: Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect, near: 0.1 },
                camera_position: eye,
                light_dir: Vec3::new(0.3, -0.2, -1.0),
                clear_color: [0.0; 3],
                fog: None,
                scattering: None,
                surface_light: None,
                camera_cut: false,
                shadow_tuning: None,
            };
            for (resolution, focus, wide) in [
                (512, false, false),
                (4096, false, false),
                (4096, true, false),
                (8192, false, false),
                (8192, true, false),
                (512, false, true),
                (4096, true, true),
            ] {
                let fit = fit(
                    &frame,
                    RenderExperiments {
                        sun_shadows: true,
                        far_shadows: true,
                        shadow_resolution: resolution,
                        near_shadow_focus: focus,
                        wide_shadow_detail: wide,
                        shadow_detail_resolution: resolution * 2,
                        ..Default::default()
                    },
                    &[],
                )
                .unwrap();
                for i in 0..fit.count {
                    let matrix = Mat4::from_cols_array(&fit.params.matrices[i]);
                    let start = match i {
                        0 => 0.1,
                        _ if wide => fit.params.splits[i - 1] * 0.65,
                        _ => fit.params.splits[i - 1] * 0.8,
                    };
                    for z in [start, fit.params.splits[i]] {
                        for x in [-1.0, 1.0] {
                            for y in [-1.0, 1.0] {
                                let world = frame.view.inverse().transform_point3(Vec3::new(
                                    x * z * 0.5_f32.tan() * aspect,
                                    y * z * 0.5_f32.tan(),
                                    -z,
                                ));
                                let p = matrix.transform_point3(world);
                                let limit = 1.0 - 24.0 / fit.params.resolutions[i];
                                assert!(p.x.abs() <= limit && p.y.abs() <= limit, "cascade {i} filter coverage: {p:?}");
                                assert!((0.0..=1.0).contains(&p.z));
                            }
                        }
                    }
                }
            }
        }
    }
}
