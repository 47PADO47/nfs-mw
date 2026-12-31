//! Normal-mapped pavement receives contact AO on ambient light and its reflection, never on sun light or highlights.
use super::tests::scene_shading;
use crate::{Renderer, gpu::test_support};
use blackbox_gfx::{
    AoMethod, AoQuality, AoSettings, BlendMode, GraphicsSettings, Instance, MeshDesc, NormalMaterialDesc, NormalModel,
    PixelFormat, RenderBackend, Shading, SurfaceLight, TextureDesc,
};
use blackbox_gfx_testkit::mesh::MeshBuilder;
use glam::{Mat4, Vec3};

const SIZE: (u32, u32) = (640, 480);

fn receiver(r: &mut Renderer, model: NormalModel, blend: BlendMode) -> Instance {
    let mut texture = |rgba: [u8; 4]| {
        r.create_texture(&TextureDesc {
            label: "AO pavement fixture",
            width: 1,
            height: 1,
            format: PixelFormat::Rgba8,
            mips: vec![&rgba],
        })
    };
    let diffuse = texture([128, 128, 128, 255]);
    let normal = texture([128, 128, 255, 255]);
    let specular = texture([64; 4]);
    let reflection = texture([48, 64, 80, 255]);
    let material = r
        .create_normal_material(&NormalMaterialDesc {
            model,
            diffuse,
            normal,
            specular,
            reflection: Some(reflection),
            roughness: None,
            uv_offset: [0.0; 2],
            surface: Default::default(),
            road: Default::default(),
        })
        .unwrap();
    let mut mesh = MeshBuilder::new();
    mesh.state(Some(diffuse), blend, Shading::WorldNormal(material));
    mesh.flat_quad(
        [
            Vec3::new(-10.0, -10.0, 0.0),
            Vec3::new(10.0, -10.0, 0.0),
            Vec3::new(10.0, 10.0, 0.0),
            Vec3::new(-10.0, 10.0, 0.0),
        ],
        [128, 128, 128, 255],
    );
    let mesh = mesh.finish();
    let tangents = vec![[1.0, 0.0, 0.0, 1.0]; mesh.vertices.len()];
    let handle = r.create_mesh(&MeshDesc {
        label: "AO normal-mapped receiver",
        vertices: &mesh.vertices,
        indices: &mesh.indices,
        secondary_uvs: None,
        tangents: Some(&tangents),
        draws: mesh.draws,
    });
    Instance::new(handle, Mat4::IDENTITY)
}

#[test]
#[ignore = "needs a GPU"]
fn pavement_receives_ambient_and_reflection_contacts_without_darkening_sun_specular() {
    let _serial = test_support::serial();
    let Some(mut r) = test_support::headless(SIZE) else { return };
    let (mut frame, _) = scene_shading(&mut r, SIZE, false, Shading::Prelit);
    r.set_render_experiments(blackbox_gfx::RenderExperiments { original_world_materials: true, ..Default::default() });
    let mut pole = MeshBuilder::new();
    pole.state(None, BlendMode::Opaque, Shading::Prelit);
    pole.cuboid(Vec3::new(-0.25, -0.25, 0.0), Vec3::new(0.25, 0.25, 2.0), [128, 128, 128, 255]);
    let pole = Instance::new(pole.finish().upload(&mut r, "AO pole"), Mat4::IDENTITY);
    let matrix = frame.projection.matrix() * frame.view;
    let samples = |x0: f32, y0: f32| -> Vec<usize> {
        (0..12)
            .flat_map(|y| {
                (0..24).map(move |x| {
                    let p = matrix.project_point3(Vec3::new(x0 + x as f32 * 0.055, y0 - y as f32 * 0.04, 0.0));
                    let px = ((p.x + 1.0) * 0.5 * SIZE.0 as f32) as usize;
                    let py = ((1.0 - p.y) * 0.5 * SIZE.1 as f32) as usize;
                    (py * SIZE.0 as usize + px) * 4
                })
            })
            .collect()
    };
    // Beside the pole, and open pavement well beyond the AO radius.
    let ground = samples(-0.65, -0.4);
    let open = samples(1.4, -1.6);
    for model in [NormalModel::Bump, NormalModel::Reflective] {
        for blend in [BlendMode::Opaque, BlendMode::AlphaTest, BlendMode::AlphaBlend] {
            let floor = receiver(&mut r, model, blend);
            let instances = [floor, pole];
            for method in AoMethod::ALL {
                for (light, reflection_scale) in [(Light::Ambient, 0.0), (Light::Direct, 0.0), (Light::Direct, 0.8)] {
                    let (ambient_light, diffuse) = match light {
                        Light::Ambient => ([0.6; 3], [0.0; 3]),
                        Light::Direct => ([0.0; 3], [0.5; 3]),
                    };
                    frame.surface_light = Some(SurfaceLight {
                        ambient: ambient_light,
                        ambient_alpha: 1.0,
                        diffuse,
                        specular: [0.2; 3],
                        specular_power: 11.0,
                        reflection_scale,
                        reflective_specular_scale: 1.0,
                        shadow_strength: 1.0,
                    });
                    r.apply_graphics(&GraphicsSettings::default());
                    let off = r.capture(SIZE.0, SIZE.1, &frame, &instances).unwrap();
                    r.apply_graphics(&GraphicsSettings {
                        ao: AoSettings { method, quality: AoQuality::High, intensity: 1.0, ..Default::default() },
                        ..Default::default()
                    });
                    let on = r.capture(SIZE.0, SIZE.1, &frame, &instances).unwrap();
                    let case = format!("{model:?}/{blend:?}/{method}/{light:?}/{reflection_scale}");
                    let dark = ground.iter().filter(|&&i| u16::from(off[i]) > u16::from(on[i]) + 2).count();
                    let received = blend != BlendMode::AlphaBlend;
                    if light == Light::Ambient && received {
                        // The reference kernel is weaker around a thin pole than analytic GTAO.
                        // Both must measurably darken the actual ground, not only the pole.
                        assert!(dark > 5, "{case}: contact must reach pavement ({dark})");
                        continue;
                    }
                    if reflection_scale > 0.0 && received && model == NormalModel::Reflective {
                        // Specular occlusion: the reflection fades in the contact, never brightens, and open
                        // pavement keeps it exactly.
                        // The weak reference kernel darkens few ground pixels, even for ambient light.
                        let expected = match method {
                            AoMethod::Ssao => 0,
                            _ => 50,
                        };
                        assert!(dark > expected, "{case}: the reflection must fade in the contact ({dark})");
                        assert!(ground.iter().all(|&i| (0..3).all(|c| on[i + c] <= off[i + c])), "{case}: brighter");
                        assert!(open.iter().all(|&i| off[i..i + 3] == on[i..i + 3]), "{case}: open pavement changed");
                        continue;
                    }
                    assert!(
                        ground.iter().all(|&i| off[i..i + 3] == on[i..i + 3]),
                        "{case}: direct light, sun specular or a transparent floor changed"
                    );
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Light {
    Ambient,
    Direct,
}

#[test]
#[ignore = "needs a GPU"]
fn a_flat_receiver_keeps_exact_zero_normal_components_in_the_prepass() {
    let _serial = test_support::serial();
    let size = (319, 237);
    let mut r = test_support::headless(size).expect("GPU adapter required");
    let (frame, instances) = super::tests::scene_shading(&mut r, size, false, blackbox_gfx::Shading::Lit);
    r.apply_graphics(&blackbox_gfx::GraphicsSettings {
        ao: blackbox_gfx::AoSettings { quality: blackbox_gfx::AoQuality::Low, ..Default::default() },
        ..Default::default()
    });
    r.render(&frame, &instances).unwrap();
    let normals = r.surfaces.as_ref().unwrap().targets.normals.clone();
    let bytes = r.read_raw_texture(normals.texture(), size, 8).unwrap();
    let mut receivers = 0;
    for pixel in bytes.as_chunks::<8>().0 {
        let n: [f32; 4] = std::array::from_fn(|channel| {
            half::f16::from_le_bytes([pixel[channel * 2], pixel[channel * 2 + 1]]).to_f32()
        });
        if n[3] < 0.5 {
            continue;
        }
        assert_eq!(n, [0.5, 0.5, 1.0, 1.0], "a flat normal must not acquire a quantization tilt");
        receivers += 1;
    }
    assert!(receivers > 1000, "fixture must cover the flat receiver");
}

/// The depth normal of a floor just ahead of a low camera spans under a millimeter per pixel at 4K. It must still be
/// the floor's normal: a wrong one replaces the stored normal and the open floor occludes itself in a band.
#[test]
#[ignore = "needs a GPU"]
fn an_open_floor_near_a_low_camera_stays_unoccluded_at_4k() {
    let _serial = test_support::serial();
    let size = (3840, 2160);
    let mut r = test_support::headless(size).expect("GPU adapter required");
    // Lit surfaces store their normal, prelit ones leave it to the depth.
    for shading in [Shading::Lit, Shading::Prelit] {
        let (mut frame, floor) = scene_shading(&mut r, size, false, shading);
        let eye = Vec3::new(0.0, -6.0, 0.3);
        frame.view = glam::camera::rh::view::look_at_mat4(eye, eye + Vec3::new(0.0, 0.966, -0.259), Vec3::Z);
        frame.camera_position = eye;
        for method in [AoMethod::Gtao, AoMethod::XeGtao] {
            r.apply_graphics(&GraphicsSettings {
                ao: AoSettings { method, quality: AoQuality::High, intensity: 1.0, ..Default::default() },
                ..Default::default()
            });
            r.capture(size.0, size.1, &frame, &floor).unwrap();
            let mask = r.read_raw_texture(r.shared.shadows.ambient.texture(), size, 1).unwrap();
            let dark = mask.iter().filter(|&&v| v < 254).count();
            assert_eq!(dark, 0, "{method}/{shading:?}: open floor self occluded, min={:?}", mask.iter().min());
        }
    }
}

/// A narrow strip of a 4K view retains the small depth steps between pixels. On a continuous floor
/// the upsampler must never discard every tap and leave a bright row through the contact shadow.
#[test]
#[ignore = "needs a GPU"]
fn xe_contact_stays_continuous_on_a_sloping_receiver() {
    let _serial = test_support::serial();
    let size = (384, 2160);
    let mut r = test_support::headless(size).expect("GPU adapter required");
    let (mut frame, scene) = scene_shading(&mut r, size, true, Shading::Prelit);
    // Look at the foot of the box so the rows just below the middle all see the floor.
    let eye = Vec3::new(0.0, -4.15, 2.6);
    frame.view = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(0.0, -0.7, 0.0), Vec3::Z);
    frame.camera_position = eye;
    frame.projection = blackbox_gfx::Projection::PerspectiveInfiniteReverse {
        fov_y: 0.65,
        aspect: size.0 as f32 / size.1 as f32,
        near: 0.1,
    };
    r.apply_graphics(&GraphicsSettings {
        ao: AoSettings { method: AoMethod::XeGtao, quality: AoQuality::High, intensity: 1.0, ..Default::default() },
        ..Default::default()
    });
    r.capture(size.0, size.1, &frame, &scene).unwrap();
    let mask = r.read_raw_texture(r.shared.shadows.ambient.texture(), size, 1).unwrap();
    let rows: Vec<f32> = mask
        .chunks_exact(size.0 as usize)
        .skip(size.1 as usize / 2 + 8)
        .take(100)
        .map(|row| row[64..320].iter().map(|&v| f32::from(v)).sum::<f32>() / 256.0)
        .collect();
    let spike = rows.windows(3).map(|p| p[1] - p[0].max(p[2])).fold(0.0, f32::max);
    assert!(rows[0] < 220.0, "missing contact shadow: {}", rows[0]);
    assert!(spike < 5.0, "bright row in contact shadow: {spike}");
}
