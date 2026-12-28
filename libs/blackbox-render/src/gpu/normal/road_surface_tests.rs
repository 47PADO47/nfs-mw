//! The road surface options leave every pixel alone while off and on other materials, and add only high-passed detail.
use blackbox_gfx::{
    BlendMode, DrawRange, FrameParams, Instance, MeshDesc, NormalMaterialDesc, PixelFormat, Projection, RenderBackend,
    RenderExperiments, RgbaImage, RoadLook, RoadSurface, RoadTraits, Shading, SurfaceDetail, SurfaceLight, TextureDesc,
    Vertex,
};
use glam::{Mat4, Vec3, Vec4};

use crate::{Renderer, gpu::test_support};

fn texture(renderer: &mut Renderer, bytes: &[u8; 4]) -> blackbox_gfx::TextureHandle {
    renderer.create_texture(&TextureDesc {
        label: "road surface fixture",
        width: 1,
        height: 1,
        format: PixelFormat::Rgba8,
        mips: vec![bytes],
    })
}

/// A flat road quad of 2 `span` x 2 `span` metres filling the view, lit from the side so slopes show.
fn capture(renderer: &mut Renderer, surface: RoadSurface, diffuse: [u8; 4], span: f32) -> RgbaImage {
    capture_at(renderer, surface, diffuse, span, Vec3::ZERO, false)
}

/// `capture` with the quad and the view moved to `origin` in the world.
/// With `lane` the quad is mapped like a lane strip: 4 m per unit of u (the line's centre near x = 0), 40 m per unit of
/// v, and `diffuse` is the colour of that line.
fn capture_at(
    renderer: &mut Renderer,
    surface: RoadSurface,
    diffuse: [u8; 4],
    span: f32,
    origin: Vec3,
    lane: bool,
) -> RgbaImage {
    capture_road(renderer, (surface, RoadTraits::default()), diffuse, span, origin, lane)
}

/// `capture_at` of a road of another place.
fn capture_road(
    renderer: &mut Renderer,
    (surface, road): (RoadSurface, RoadTraits),
    diffuse: [u8; 4],
    span: f32,
    origin: Vec3,
    lane: bool,
) -> RgbaImage {
    // A lane strip is 128 texels of grey asphalt across with the given colour as a line in columns 2-4, as stock.
    let diffuse = match lane {
        true => {
            let row: Vec<u8> =
                (0..128).flat_map(|x| if (2..5).contains(&x) { diffuse } else { [90, 90, 90, 255] }).collect();
            renderer.create_texture(&TextureDesc {
                label: "road surface fixture strip",
                width: 128,
                height: 1,
                format: PixelFormat::Rgba8,
                mips: vec![&row],
            })
        }
        false => texture(renderer, &diffuse),
    };
    let normal = texture(renderer, &[128, 128, 255, 255]);
    let specular = texture(renderer, &[64, 64, 64, 255]);
    let material = renderer
        .create_normal_material(&NormalMaterialDesc {
            model: blackbox_gfx::NormalModel::Bump,
            reflection: None,
            diffuse,
            normal,
            specular,
            roughness: Some(0.86),
            uv_offset: [0.0; 2],
            surface,
            road,
        })
        .expect("native normal-mapped materials");
    let vertices = [[-1.0, -1.0, 1.0], [-1.0, 1.0, 1.0], [1.0, 1.0, 1.0], [1.0, -1.0, 1.0]].map(|position| Vertex {
        position: [position[0] * span, position[1] * span, position[2]],
        normal: [0.0, 0.0, 1.0],
        color_bgra: [191, 191, 191, 255],
        uv: match lane {
            // v follows the world along the strip, as far down a road v is large.
            true => [position[0] * span / 4.0 + 0.0234, (position[1] * span + origin.y) / 40.0],
            false => [0.25, 0.5],
        },
    });
    let mesh = renderer.create_mesh(&MeshDesc {
        label: "road surface fixture quad",
        vertices: &vertices,
        secondary_uvs: None,
        tangents: Some(&[[1.0, 0.0, 0.0, 1.0]; 4]),
        indices: &[0, 1, 2, 0, 2, 3],
        draws: vec![DrawRange {
            first_index: 0,
            index_count: 6,
            base_vertex: 0,
            texture: Some(diffuse),
            blend: BlendMode::Opaque,
            shading: Shading::WorldNormal(material),
            two_sided: true,
        }],
    });
    let frame = FrameParams {
        view: Mat4::from_cols(Vec4::X / span, Vec4::Y / span, Vec4::new(0.0, 0.0, 0.5, 0.0), Vec4::W)
            * Mat4::from_translation(-origin),
        projection: Projection::Identity,
        camera_position: origin + Vec3::new(0.0, 0.0, 3.0),
        light_dir: -Vec3::new(0.6, 0.0, 0.8),
        clear_color: [0.0; 3],
        fog: None,
        scattering: None,
        surface_light: Some(SurfaceLight {
            shadow_strength: 1.0,
            ambient: [0.2, 0.2, 0.2],
            ambient_alpha: 0.5,
            diffuse: [0.5, 0.5, 0.5],
            specular: [0.3, 0.3, 0.3],
            specular_power: 11.0,
            reflection_scale: 0.0,
            reflective_specular_scale: 1.0,
        }),
        camera_cut: false,
        shadow_tuning: None,
    };
    renderer.render(&frame, &[Instance::new(mesh, Mat4::from_translation(origin))]).unwrap();
    let image = renderer.read_output().expect("headless output").unwrap();
    renderer.destroy_mesh(mesh);
    renderer.destroy_normal_material(material);
    for texture in [diffuse, normal, specular] {
        renderer.destroy_texture(texture);
    }
    image
}

/// A height rippling along x and y, 16 texels a wave, on a 64-texel field: slopes up to 0.08, like the asphalt field's RMS.
fn ripples() -> SurfaceDetail {
    let n = 64;
    let height = (0..n * n)
        .map(|i| {
            let (x, y) = ((i % n) as f32, (i / n) as f32);
            (128.0 + 20.0 * (x * std::f32::consts::TAU / 16.0).sin() * (y * std::f32::consts::TAU / 16.0).cos()) as u8
        })
        .collect();
    SurfaceDetail { size: 64, height, roughness: vec![128; 64 * 64], slope_per_step: 0.01, roughness_per_step: 0.001 }
}

fn mean_red(image: &RgbaImage) -> f64 {
    let pixels: Vec<u8> =
        (0..64).flat_map(|y| (0..64).map(move |x| (x, y))).map(|(x, y)| image.pixel(x, y).unwrap()[0]).collect();
    pixels.iter().map(|&v| f64::from(v)).sum::<f64>() / pixels.len() as f64
}

#[test]
#[ignore = "needs a GPU"]
fn road_surface_options_change_only_flagged_roads_while_on() {
    let _gpu = test_support::serial();
    let mut renderer = Renderer::headless((64, 64), test_support::options()).expect("selected GPU API");
    let off = RenderExperiments { original_world_materials: true, ..Default::default() };
    renderer.set_render_experiments(off);
    let asphalt = [90, 90, 90, 255];
    let untouched = capture(&mut renderer, RoadSurface::Other, asphalt, 1.0);
    renderer.set_surface_detail(&ripples());
    assert_eq!(
        capture(&mut renderer, RoadSurface::Asphalt, asphalt, 1.0),
        untouched,
        "off: class and field are not read"
    );
    assert_eq!(capture(&mut renderer, RoadSurface::Marking, asphalt, 1.0), untouched, "off: no paint response");
    // The field repeats every 4 m, so the 2 m quad's 3 cm pixels are about four detail texels each.
    let on = RenderExperiments { road_detail: true, road_detail_scale: 4.0, road_paint: true, ..off };
    renderer.set_render_experiments(on);
    assert_eq!(
        capture(&mut renderer, RoadSurface::Other, asphalt, 1.0),
        untouched,
        "on: other materials are untouched"
    );
    let detailed = capture(&mut renderer, RoadSurface::Asphalt, asphalt, 1.0);
    assert_ne!(detailed, untouched, "on: asphalt takes the detail");
    let (before, shift) = (mean_red(&untouched), mean_red(&detailed) - mean_red(&untouched));
    assert!(shift.abs() < 0.02 * before, "the detail is high-pass: mean red moved by {shift} of {before}");
    // White paint covers the whole quad: no aggregate on it (and no local lights to retroreflect).
    let paint = [200, 200, 200, 255];
    renderer.set_render_experiments(off);
    let plain_paint = capture(&mut renderer, RoadSurface::Marking, paint, 1.0);
    renderer.set_render_experiments(on);
    let painted = capture(&mut renderer, RoadSurface::Marking, paint, 1.0);
    for (x, y) in [(10, 10), (32, 32), (50, 20)] {
        let (a, b) = (plain_paint.pixel(x, y).unwrap(), painted.pixel(x, y).unwrap());
        assert!(a.iter().zip(b).all(|(a, b)| a.abs_diff(b) <= 1), "paint keeps its normal at ({x},{y}): {a:?} {b:?}");
    }
}

#[test]
#[ignore = "needs a GPU"]
fn road_variation_changes_flagged_roads_and_keeps_their_mean() {
    let _gpu = test_support::serial();
    let mut renderer = Renderer::headless((64, 64), test_support::options()).expect("selected GPU API");
    let off = RenderExperiments { original_world_materials: true, ..Default::default() };
    let on =
        RenderExperiments { road_variation: true, road_variation_strength: 1.0, road_variation_scale: 10.0, ..off };
    // 200 m of road: some twenty patches of the largest noise across.
    let (asphalt, paint, span) = ([90, 90, 90, 255], [200, 200, 200, 255], 100.0);
    renderer.set_render_experiments(off);
    let plain = capture(&mut renderer, RoadSurface::Asphalt, asphalt, span);
    let plain_paint = capture(&mut renderer, RoadSurface::Marking, paint, span);
    renderer.set_render_experiments(on);
    assert_eq!(capture(&mut renderer, RoadSurface::Other, asphalt, span), plain, "other materials are untouched");
    let varied = capture(&mut renderer, RoadSurface::Asphalt, asphalt, span);
    assert_ne!(varied, plain, "asphalt varies");
    let (before, shift) = (mean_red(&plain), mean_red(&varied) - mean_red(&plain));
    assert!(shift.abs() < 0.02 * before, "variation keeps the mean: moved by {shift} of {before}");
    let spread = (0..64)
        .map(|x| f64::from(varied.pixel(x, 32).unwrap()[0]))
        .fold((f64::MAX, f64::MIN), |(lo, hi), v| (lo.min(v), hi.max(v)));
    assert!(spread.1 - spread.0 >= 4.0, "visible tone changes along the road: {spread:?}");
    let worn = capture(&mut renderer, RoadSurface::Marking, paint, span);
    assert!(mean_red(&worn) < mean_red(&plain_paint), "paint wears towards the asphalt under it");
    renderer.set_render_experiments(RenderExperiments { road_variation_strength: 0.0, ..on });
    assert_eq!(capture(&mut renderer, RoadSurface::Asphalt, asphalt, span), plain, "strength zero is off");
}

#[test]
#[ignore = "needs a GPU"]
fn a_declared_paint_mask_in_alpha_replaces_the_colour_test() {
    let _gpu = test_support::serial();
    let mut renderer = Renderer::headless((64, 64), test_support::options()).expect("selected GPU API");
    let off = RenderExperiments { original_world_materials: true, ..Default::default() };
    // Dark, asphalt-coloured texels: the colour test sees no paint; the alpha says paint (255) or asphalt (0).
    let (painted, bare) = ([90, 90, 90, 255], [90, 90, 90, 0]);
    renderer.set_render_experiments(off);
    let plain = capture(&mut renderer, RoadSurface::MaskedMarking, bare, 100.0);
    assert_eq!(
        capture(&mut renderer, RoadSurface::MaskedMarking, painted, 100.0),
        plain,
        "off: the mask shows nothing"
    );
    let on =
        RenderExperiments { road_variation: true, road_variation_strength: 1.0, road_variation_scale: 10.0, ..off };
    renderer.set_render_experiments(on);
    let as_paint = capture(&mut renderer, RoadSurface::MaskedMarking, painted, 100.0);
    let as_asphalt = capture(&mut renderer, RoadSurface::MaskedMarking, bare, 100.0);
    assert_ne!(as_paint, as_asphalt, "the alpha decides what is paint");
    assert_eq!(
        capture(&mut renderer, RoadSurface::Marking, painted, 100.0),
        capture(&mut renderer, RoadSurface::Marking, bare, 100.0),
        "without the declaration the alpha is not a paint mask"
    );
}

#[test]
#[ignore = "needs a GPU"]
fn road_variation_keeps_the_mean_in_linear_light_over_many_places() {
    let _gpu = test_support::serial();
    let mut renderer = Renderer::headless((64, 64), test_support::options()).expect("selected GPU API");
    let off = RenderExperiments { original_world_materials: true, ..Default::default() };
    let on = RenderExperiments { road_variation: true, road_variation_strength: 1.0, ..off };
    let linear = |image: &RgbaImage| {
        let values: Vec<f64> =
            image.rgba.as_chunks::<4>().0.iter().map(|p| (f64::from(p[1]) / 255.0).powf(2.2)).collect();
        values.iter().sum::<f64>() / values.len() as f64
    };
    let (mut before, mut after) = (0.0, 0.0);
    for i in 0..12 {
        let origin = Vec3::new(1237.0 * i as f32 - 7000.0, 911.0 * (i % 5) as f32 - 1800.0, 0.0);
        renderer.set_render_experiments(off);
        before += linear(&capture_at(&mut renderer, RoadSurface::Asphalt, [90, 90, 90, 255], 100.0, origin, false));
        renderer.set_render_experiments(on);
        after += linear(&capture_at(&mut renderer, RoadSurface::Asphalt, [90, 90, 90, 255], 100.0, origin, false));
    }
    let shift = after / before - 1.0;
    eprintln!("road variation, linear mean over 12 places of 200 m: {:+.2} %", 100.0 * shift);
    assert!(shift.abs() < 0.01, "linear mean moved by {:+.2} %", 100.0 * shift);
}

#[test]
#[ignore = "needs a GPU"]
fn raised_markers_sit_on_yellow_centre_lines_only_while_on() {
    let _gpu = test_support::serial();
    let mut renderer = Renderer::headless((64, 64), test_support::options()).expect("selected GPU API");
    let off = RenderExperiments { original_world_materials: true, ..Default::default() };
    let paint = RenderExperiments { road_paint: true, road_paint_markers: false, ..off };
    let markers = RenderExperiments { road_paint_markers: true, ..paint };
    // A strip with a yellow line, seen 1 x 1 m around the marker at x = 0, y = 4 m (markers sit at 4 m and every 8 m
    // after, between the strip's segment seams); then one with a grey line.
    let (yellow, grey) = ([170, 150, 40, 255], [90, 90, 90, 255]);
    let at = Vec3::new(0.0, 4.0, 0.0);
    renderer.set_render_experiments(paint);
    let without = capture_at(&mut renderer, RoadSurface::Marking, yellow, 0.5, at, true);
    let plain_grey = capture_at(&mut renderer, RoadSurface::Marking, grey, 0.5, at, true);
    renderer.set_render_experiments(markers);
    let with = capture_at(&mut renderer, RoadSurface::Marking, yellow, 0.5, at, true);
    assert_ne!(with.pixel(32, 32), without.pixel(32, 32), "a marker at the line's centre");
    assert_eq!(with.pixel(4, 4), without.pixel(4, 4), "nothing 40 cm away");
    let grey_road = capture_at(&mut renderer, RoadSurface::Marking, grey, 0.5, at, true);
    assert_eq!(grey_road, plain_grey, "no yellow line, no marker");
    // Two kilometres down the strip (v = 50) a marker still sits every 8 m, and none at the seam 4 m from one.
    let far = Vec3::new(0.0, 2004.0, 0.0);
    let far_with = capture_at(&mut renderer, RoadSurface::Marking, yellow, 0.5, far, true);
    let between = capture_at(&mut renderer, RoadSurface::Marking, yellow, 0.5, far - Vec3::Y * 4.0, true);
    renderer.set_render_experiments(paint);
    let far_without = capture_at(&mut renderer, RoadSurface::Marking, yellow, 0.5, far, true);
    let between_without = capture_at(&mut renderer, RoadSurface::Marking, yellow, 0.5, far - Vec3::Y * 4.0, true);
    assert_ne!(far_with.pixel(32, 32), far_without.pixel(32, 32), "a marker 2 km down the strip");
    assert_eq!(between, between_without, "none halfway between markers");
}

#[test]
#[ignore = "needs a GPU"]
fn leaves_scatter_off_the_wheel_paths_and_keep_the_mean() {
    let _gpu = test_support::serial();
    let mut renderer = Renderer::headless((256, 256), test_support::options()).expect("selected GPU API");
    let off = RenderExperiments { original_world_materials: true, ..Default::default() };
    let bare = RenderExperiments { road_variation: true, road_variation_leaves: false, ..off };
    let leaves = RenderExperiments { road_variation_leaves: true, ..bare };
    // Linear luminance: leaves are brown, so one channel alone would not show their brightness.
    let linear = |image: &RgbaImage| {
        let channel = |v: u8| (f64::from(v) / 255.0).powf(2.2);
        let values: Vec<f64> = image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .map(|p| 0.2126 * channel(p[0]) + 0.7152 * channel(p[1]) + 0.0722 * channel(p[2]))
            .collect();
        values.iter().sum::<f64>() / values.len() as f64
    };
    let (mut before, mut after, mut changed) = (0.0, 0.0, 0);
    for i in 0..10 {
        // 3 m squares of lane strip near its edge (x = 0), where leaves gather, at places 70 m apart.
        let origin = Vec3::new(70.0 * i as f32, 43.0 * i as f32, 0.0);
        renderer.set_render_experiments(bare);
        let a = capture_at(&mut renderer, RoadSurface::Asphalt, [90, 90, 90, 255], 1.5, origin, true);
        renderer.set_render_experiments(leaves);
        let b = capture_at(&mut renderer, RoadSurface::Asphalt, [90, 90, 90, 255], 1.5, origin, true);
        changed += usize::from(a != b);
        (before, after) = (before + linear(&a), after + linear(&b));
    }
    let shift = after / before - 1.0;
    eprintln!("leaves: {changed} of 10 places, linear mean {:+.2} %", 100.0 * shift);
    assert!(changed >= 3, "leaves in some places: {changed}");
    assert!(shift.abs() < 0.02, "leaves keep the mean: {:+.2} %", 100.0 * shift);
}

#[test]
#[ignore = "needs a GPU"]
fn leaf_atlas_coverage_controls_the_rendered_litter() {
    let _gpu = test_support::serial();
    let mut renderer = Renderer::headless((256, 256), test_support::options()).expect("selected GPU API");
    let field = ripples();
    let atlas = |a| [180, 90, 40, a].repeat((field.size * field.size) as usize);
    let at = Vec3::new(0.0, 0.0, 0.0);
    let shot = |r: &mut Renderer| capture_at(r, RoadSurface::Asphalt, [90, 90, 90, 255], 1.5, at, true);
    let opts = RenderExperiments { original_world_materials: true, road_variation: true, ..Default::default() };
    renderer.set_surface_detail_with_leaves(&field, Some(&atlas(0)));
    renderer.set_render_experiments(RenderExperiments { road_variation_leaves: false, ..opts });
    let ground = shot(&mut renderer);
    renderer.set_render_experiments(RenderExperiments { road_variation_leaves: true, ..opts });
    assert_eq!(shot(&mut renderer), ground, "transparent cutouts leave the road intact");
    renderer.set_surface_detail_with_leaves(&field, Some(&atlas(255)));
    assert_ne!(shot(&mut renderer), ground, "covered texels draw");
    renderer.set_render_experiments(RenderExperiments { road_variation_leaves: false, ..opts });
    assert_eq!(shot(&mut renderer), ground, "switching leaves off restores the road");
}

#[test]
#[ignore = "needs a GPU"]
fn a_look_changes_its_own_roads_only_and_joins_the_first() {
    let _gpu = test_support::serial();
    let mut renderer = Renderer::headless((64, 64), test_support::options()).expect("selected GPU API");
    let opts = RenderExperiments { original_world_materials: true, road_variation: true, ..Default::default() };
    renderer.set_render_experiments(opts);
    let grey = [90, 90, 90, 255];
    let shot = |r: &mut Renderer, look: u8, x: f32| {
        let road = RoadTraits { look, concrete: false };
        capture_road(r, (RoadSurface::Asphalt, road), grey, 1.5, Vec3::new(x, 0.0, 0.0), true)
    };
    let (first, second) = (shot(&mut renderer, 0, 0.0), shot(&mut renderer, 1, 0.0));
    assert_eq!(first, second, "until looks are given every look is the options' own");
    // Look 1 is dark and bare from x = 100 on, and look 0's at x = 0 and before.
    let mut looks = [RoadLook::default(); 4];
    looks[1] = RoadLook { brightness: 0.5, stains: 0.0, leaves: 0.0, join: [0.01, 0.0, 0.0], ..RoadLook::default() };
    renderer.set_road_looks(&looks);
    assert_eq!(shot(&mut renderer, 0, 0.0), first, "the first look stays");
    let (start, half) = (mean_red(&shot(&mut renderer, 1, -2.0)), mean_red(&shot(&mut renderer, 1, 50.0)));
    let end = mean_red(&shot(&mut renderer, 1, 200.0));
    assert!(end < half - 3.0 && half < start - 3.0, "darker along the join: {start} {half} {end}");
    renderer.set_render_experiments(RenderExperiments { road_variation: false, ..opts });
    let plain = shot(&mut renderer, 0, 200.0);
    assert_eq!(shot(&mut renderer, 1, 200.0), plain, "with the options off a look shows nothing");
}
