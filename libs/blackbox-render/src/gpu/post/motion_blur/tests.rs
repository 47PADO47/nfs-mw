//! The velocity blur on a real backend: a still red box in front of a striped wall that moves sideways.

use blackbox_gfx::{MotionBlur, SharpCar};
use glam::{Mat4, Vec3};

use super::super::tests::{Gpu, temporal_frame};
use super::super::{PassContext, PostChain};
use super::uniforms;
use crate::gpu::targets::{FrameTargets, HDR_FORMAT, MOTION_FORMAT};
use crate::gpu::temporal::TemporalFrame;

const SIZE: (u32, u32) = (256, 128);
const BOX_X: std::ops::Range<usize> = 96..160;
const BOX_Y: std::ops::Range<usize> = 32..96;

/// Paints colour, vectors and depth. The wall moves 40 pixels a frame to the left; the box does not move.
const SCENE: &str = "
struct Out { @location(0) colour: vec4<f32>, @location(1) motion: vec2<f32>, @builtin(frag_depth) depth: f32 };
@vertex fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    let p = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    return vec4<f32>(p * 2.0 - 1.0, 0.5, 1.0);
}
@fragment fn fs(@builtin(position) at: vec4<f32>) -> Out {
    if at.x >= 96.0 && at.x < 160.0 && at.y >= 32.0 && at.y < 96.0 {
        return Out(vec4<f32>(1.0, 0.0, 0.0, 1.0), vec2<f32>(0.0), 0.05);
    }
    let stripe = f32((i32(at.x) / 4) % 2);
    return Out(vec4<f32>(0.0, stripe, stripe, 1.0), vec2<f32>(40.0 / 128.0, 0.0), 0.001);
}";

fn paint(gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, scene: &FrameTargets) {
    let module = gpu.device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(SCENE.into()),
    });
    let target = |format| Some(wgpu::ColorTargetState { format, blend: None, write_mask: wgpu::ColorWrites::ALL });
    let pipeline = gpu.device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: None,
        vertex: wgpu::VertexState {
            module: &module,
            entry_point: Some("vs"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        primitive: Default::default(),
        depth_stencil: Some(wgpu::DepthStencilState {
            format: crate::gpu::resources::DEPTH_FORMAT,
            depth_write_enabled: Some(true),
            depth_compare: Some(wgpu::CompareFunction::Always),
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        fragment: Some(wgpu::FragmentState {
            module: &module,
            entry_point: Some("fs"),
            compilation_options: Default::default(),
            targets: &[target(HDR_FORMAT), target(MOTION_FORMAT)],
        }),
        multiview_mask: None,
        cache: None,
    });
    let motion = scene.motion.as_ref().unwrap();
    let attach = |view| {
        Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store },
        })
    };
    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: None,
        color_attachments: &[attach(&scene.color_view), attach(&motion.view)],
        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
            view: &motion.depth,
            depth_ops: Some(wgpu::Operations { load: wgpu::LoadOp::Clear(0.0), store: wgpu::StoreOp::Store }),
            stencil_ops: None,
        }),
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    });
    pass.set_pipeline(&pipeline);
    pass.draw(0..3, 0..1);
}

fn blurred(gpu: &Gpu, wish: MotionBlur, frame: TemporalFrame) -> Vec<[u8; 4]> {
    with_streaks(gpu, wish, frame, &blackbox_gfx::EffectLayer::default())
}

fn with_streaks(gpu: &Gpu, wish: MotionBlur, frame: TemporalFrame, layer: &blackbox_gfx::EffectLayer) -> Vec<[u8; 4]> {
    let mut chain = PostChain::new(&gpu.device, None);
    assert!(chain.set_motion_blur(&gpu.device, Some(wish)), "it comes into the chain");
    assert!(!chain.set_motion_blur(&gpu.device, Some(wish)), "and stays");
    chain.set_blur_emitters(&gpu.device, &gpu.queue, layer);
    assert_eq!(chain.names(), [super::NAME]);
    let scene = FrameTargets::with_motion(&gpu.device, HDR_FORMAT, SIZE);
    gpu.picture(SIZE, |encoder, view, format| {
        paint(gpu, encoder, &scene);
        let ctx = PassContext {
            device: &gpu.device,
            queue: &gpu.queue,
            scene: &scene,
            output_size: SIZE,
            temporal: None,
            motion: Some(&frame),
            guides: None,
            frame_generation: false,
            secondary_view: false,
            flash: Default::default(),
            night: 0.0,
            dlss_model: 0,
            reconstruction_preset: 0,
            warming: false,
            prefix: None,
            rain: None,
        };
        chain.encode(&ctx, encoder, (view, format));
    })
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn a_still_thing_stays_sharp_in_front_of_a_streaked_wall() {
    let _lock = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let wish = MotionBlur { exposure: 1.0 / 60.0, frame_time: 1.0 / 60.0, camera_turns: 1.0, car: None };
    let frame = TemporalFrame { reset: false, ..temporal_frame() };
    let sharp = blurred(&gpu, MotionBlur { exposure: 0.0, ..wish }, frame);
    let streaked = blurred(&gpu, wish, frame);
    assert_eq!(blurred(&gpu, wish, TemporalFrame { reset: true, ..frame }), sharp, "nothing after a cut");
    let contrast = |picture: &[[u8; 4]], y: usize| {
        let row = picture[y * SIZE.0 as usize..][16..80].iter().map(|p| p[1]);
        row.clone().max().unwrap() - row.min().unwrap()
    };
    assert_eq!(contrast(&sharp, 64), 255);
    assert!(contrast(&streaked, 64) < 110, "the stripes run together: {}", contrast(&streaked, 64));
    for (index, pixel) in streaked.iter().enumerate() {
        let (x, y) = (index % SIZE.0 as usize, index / SIZE.0 as usize);
        let inside = BOX_X.contains(&x) && BOX_Y.contains(&y);
        // The rim of the box may mix within one half-size pixel.
        let rim = (x.abs_diff(96) < 3 || x.abs_diff(160) < 3) || (y.abs_diff(32) < 3 || y.abs_diff(96) < 3);
        match inside {
            true => assert!(pixel[0] > 200 || rim, "the box fades at {x},{y}: {pixel:?}"),
            false => assert!(pixel[0] < 40 || rim, "the box bleeds at {x},{y}: {pixel:?}"),
        }
    }
}

#[test]
#[ignore = "needs a GPU"]
fn exposed_streaks_ignore_background_motion_only_in_front_of_the_wall() {
    let _lock = crate::gpu::test_support::serial();
    let gpu = Gpu::new(crate::gpu::init::wgpu_backends(crate::gpu::test_support::test_api()));
    let wish = MotionBlur { exposure: 1.0 / 60.0, frame_time: 1.0 / 60.0, camera_turns: 1.0, car: None };
    // A telephoto view makes the thin test stripe wide enough to measure several bars.
    let frame = TemporalFrame { reset: false, fov_y: 0.04, ..temporal_frame() };
    let mut layer = blackbox_gfx::EffectLayer::default();
    for (x, z) in [(-0.65, 0.02), (0.65, 0.0005)] {
        let corners = [(-0.2, -0.3), (0.2, -0.3), (0.2, 0.3), (-0.2, 0.3)];
        blackbox_gfx::EffectLayer::quad(&mut layer.streaks, corners.map(|(dx, y)| Vec3::new(x + dx, y, z)), [255; 4]);
    }
    let picture = with_streaks(&gpu, wish, frame, &layer);
    let contrast = |picture: &[[u8; 4]], x: usize| {
        let stripe = picture[64 * SIZE.0 as usize + x..][..12].iter().map(|p| p[1]);
        stripe.clone().max().unwrap() - stripe.min().unwrap()
    };
    assert_eq!(contrast(&picture, 38), 255, "the exposed stripe stays sharp");
    assert!(contrast(&picture, 204) < 110, "a hidden streak cannot cut a hole in the blur");
    layer.drifting_streaks.push(0..6);
    let drifting = with_streaks(&gpu, wish, frame, &layer);
    assert!(contrast(&drifting, 38) < 110, "drifting embers take the full scene blur");
    layer.drifting_streaks.clear();
    let wide = with_streaks(&gpu, wish, TemporalFrame { fov_y: 1.0, ..frame }, &layer);
    assert!(contrast(&wide, 38) < 110, "a wide light ribbon lets the road move through it");
    // Keep the same screen footprint and depth, but put it eight times as far away.
    // At W = 1, confusing W with 1/W would pass every check above.
    let far = TemporalFrame { unjittered: frame.unjittered * 8.0, ..frame };
    let ribbon = with_streaks(&gpu, wish, far, &layer);
    assert!(contrast(&ribbon, 38) < 110, "a distant wide ribbon must not freeze the road");
}

fn block(frame: &TemporalFrame, turns: f32, car: Option<(Mat4, Mat4)>) -> super::Uniforms {
    let wish = MotionBlur {
        exposure: 1.0 / 120.0,
        frame_time: 1.0 / 60.0,
        camera_turns: turns,
        car: car.map(|(_, to_world)| SharpCar { to_world, half: Vec3::ONE }),
    };
    uniforms(&wish, car.map(|(before, _)| before), frame, 0.5, 1080.0)
}

fn view(yaw: f32, at: Vec3) -> Mat4 {
    let projection = glam::camera::rh::proj::directx::perspective_infinite_reverse(1.0, 1.6, 0.5);
    projection * glam::camera::rh::view::look_to_mat4(at, Vec3::new(yaw.cos(), yaw.sin(), 0.0), Vec3::Z)
}

fn through(matrix: &[f32; 16], ndc: Vec3) -> Vec3 {
    Mat4::from_cols_array(matrix).project_point3(ndc)
}

#[test]
fn travel_is_not_a_turn_and_a_turn_is_the_same_at_any_distance() {
    let at = Vec3::new(4000.0, -2500.0, 120.0);
    let travel =
        TemporalFrame { unjittered: view(0.3, at + Vec3::X * 2.0), previous: view(0.3, at), ..temporal_frame() };
    let still = through(&block(&travel, 0.0, None).turned, Vec3::new(0.4, -0.2, 0.0));
    assert!(still.truncate().distance(glam::Vec2::new(0.4, -0.2)) < 1e-3, "{still}");
    let turn = TemporalFrame { unjittered: view(0.3, at), previous: view(0.25, at), ..temporal_frame() };
    let point = at + Vec3::new(30.0, 8.0, -1.0);
    let (now, before) = (turn.unjittered.project_point3(point), turn.previous.project_point3(point));
    let turned = through(&block(&turn, 0.0, None).turned, now.truncate().extend(0.0));
    assert!(turned.truncate().distance(before.truncate()) < 2e-3, "{turned} {before}");
}

#[test]
fn a_point_on_the_car_is_found_where_the_car_was() {
    let at = Vec3::new(4000.0, -2500.0, 120.0);
    let frame = TemporalFrame { unjittered: view(0.3, at + Vec3::X), previous: view(0.3, at), ..temporal_frame() };
    let place = |x: f32| Mat4::from_translation(at + Vec3::new(8.0 + x, 2.0, -1.0));
    let (before, now) = (place(0.0), place(1.1));
    let block = block(&frame, 0.0, Some((before, now)));
    let mark = Vec3::new(0.4, 0.3, 0.2);
    let seen = frame.unjittered.project_point3(now.transform_point3(mark));
    assert!(through(&block.in_car, seen).distance(mark) < 0.02);
    let was = frame.previous.project_point3(before.transform_point3(mark));
    assert!(through(&block.with_car, seen).truncate().distance(was.truncate()) < 1e-3);
}

#[test]
#[ignore = "needs a Vulkan GPU"]
fn a_jet_without_a_player_keeps_its_bright_root_but_leaves_the_tip_and_road_moving() {
    let _lock = crate::gpu::test_support::serial();
    let gpu = Gpu::new(wgpu::Backends::VULKAN);
    let wish = MotionBlur { exposure: 1.0 / 60.0, frame_time: 1.0 / 60.0, camera_turns: 1.0, car: None };
    let frame = TemporalFrame { reset: false, ..temporal_frame() };
    let road = blurred(&gpu, wish, frame);
    let mut layer = blackbox_gfx::EffectLayer::default();
    // In this identity view the pipe projects to (46, 96) and the tip to (46, 32).
    let location = Vec3::new(-0.64, 0.0, 0.02);
    layer.flames.push(blackbox_gfx::FlameVolume {
        texture: blackbox_gfx::TextureHandle::from_raw(1),
        to_world: Mat4::from_translation(location) * Mat4::from_scale(Vec3::new(0.35, 1.0, 0.35)),
        time: 0.0,
        seed: 0.0,
        blue: true,
        intensity: 1.0,
        appearance: Default::default(),
    });
    let jet = with_streaks(&gpu, wish, frame, &layer);
    let at = |y: usize| y * SIZE.0 as usize + 46;
    assert!(jet[at(96)][1] > road[at(96)][1] + 30, "the bright stripe at the pipe stays distinct");
    assert!(jet[..at(48)] == road[..at(48)], "no sharp footprint at or past the tip");
}
