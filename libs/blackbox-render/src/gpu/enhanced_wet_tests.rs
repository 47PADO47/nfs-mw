//! Spatial water response: original pixels, vertical receivers, stable patches and rain animation.
use super::*;

fn draw(r: &mut Renderer, mesh: MeshHandle, water: SurfaceWater, vertical: bool) -> RgbaImage {
    r.set_surface_water(water);
    let mut f = frame();
    f.view = Mat4::from_scale(Vec3::new(0.05, 0.05, 1.0));
    f.camera_position = Vec3::new(0.0, -50.0, 8.0);
    let light = f.surface_light.as_mut().unwrap();
    light.ambient = [0.3; 3];
    light.diffuse = [0.4; 3];
    light.specular = [0.8; 3];
    let transform = match vertical {
        true => Mat4::from_rotation_x(std::f32::consts::FRAC_PI_2),
        false => Mat4::IDENTITY,
    };
    f.view *= transform.inverse();
    r.render(&f, &[Instance::new(mesh, transform)]).unwrap();
    r.read_output().unwrap().unwrap()
}

#[test]
#[ignore = "requires Vulkan hardware ray queries and BLACKBOX_RT_REFLECTIONS=1"]
fn vulkan_rt_reflects_offscreen_textures_and_updates_removed_instances() {
    if std::env::var("BLACKBOX_RT_REFLECTIONS").as_deref() != Ok("1")
        || test_support::test_api() != crate::Backend::Vulkan
    {
        eprintln!("Vulkan hardware RT test requires explicit opt-in");
        return;
    }
    use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
    let _gpu = test_support::serial();
    let mut r = Renderer::headless((257, 193), test_support::options()).unwrap();
    assert!(r.ray_reflections.is_some(), "this test must actually enable Vulkan hardware RT");
    let black = upload(&mut r, [0, 0, 0, 255]);
    let flat = upload(&mut r, [128, 128, 255, 255]);
    let mask = upload(&mut r, [255; 4]);
    let mat = material(&mut r, [black, flat, mask], None);
    let road = quad(&mut r, [-30.0, -30.0, 30.0, 30.0], [255; 4], black, Shading::WorldNormal(mat));
    let road = Instance::new(road, Mat4::from_translation(Vec3::new(0.0, 0.0, -0.5)));
    let red = upload(&mut r, [220, 10, 5, 255]);
    let mut wall = MeshBuilder::new();
    wall.state(Some(red), BlendMode::Opaque, Shading::Prelit);
    wall.flat_quad(
        [
            Vec3::new(-8.0, 16.0, 6.0),
            Vec3::new(-8.0, 16.0, 10.0),
            Vec3::new(8.0, 16.0, 10.0),
            Vec3::new(8.0, 16.0, 6.0),
        ],
        prelit([1.0; 3], 1.0),
    );
    let mut wall_data = wall.finish();
    let wall = Instance::new(wall_data.upload(&mut r, "RT offscreen textured wall"), Mat4::IDENTITY);
    let mut f = frame();
    f.camera_position = Vec3::new(0.0, -8.0, 6.0);
    f.view = glam::camera::rh::view::look_at_mat4(f.camera_position, Vec3::ZERO, Vec3::Z);
    f.projection = Projection::PerspectiveInfiniteReverse { fov_y: 0.8, aspect: 257.0 / 193.0, near: 0.1 };
    let options = RenderExperiments {
        original_world_materials: true,
        enhanced_wet_surfaces: true,
        puddle_coverage: 1.0,
        road_reflection_range: 120.0,
        road_reflection_fade: 0.1,
        ..Default::default()
    };
    r.set_render_experiments(options);
    r.set_surface_water(SurfaceWater { dampness: 1.0, pooling: 1.0, ..Default::default() });
    let cube = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&cube; 6] });
    r.set_ray_reflection_instances(&[]);
    r.render(&f, &[road]).unwrap();
    let absent = r.read_output().unwrap().unwrap();
    r.set_ray_reflection_instances(&[wall]);
    r.render(&f, &[road]).unwrap();
    let reflected = r.read_output().unwrap().unwrap();
    let red_pixels = reflected
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(absent.rgba.as_chunks::<4>().0.iter())
        .filter(|(b, a)| b[0] > a[0].saturating_add(15) && b[0] > b[1].saturating_add(15))
        .count();
    assert!(red_pixels > 100, "offscreen textured wall must reflect: {red_pixels}");
    // The RT-only path has no raster hit to reuse for an offscreen wall.
    r.set_render_experiments(RenderExperiments { ray_road_screen_reuse: 0.0, ..options });
    r.render(&f, &[road]).unwrap();
    assert_eq!(reflected, r.read_output().unwrap().unwrap(), "offscreen rays need no screen snapshot");
    let contours = RenderExperiments { puddle_ripples: true, ..options };
    let film = SurfaceWater { dampness: 1.0, ..Default::default() };
    r.set_render_experiments(contours);
    r.set_surface_water(film);
    assert!(!r.road_reflections_active(&f, false), "film alone needs no RT redraw");
    r.render(&f, &[road]).unwrap();
    let drained = r.read_output().unwrap().unwrap();
    r.set_surface_water(SurfaceWater { pooling: 1.0, ..film });
    assert!(r.road_reflections_active(&f, false), "the first pool restores the redraw");
    r.render(&f, &[road]).unwrap();
    assert_ne!(drained, r.read_output().unwrap().unwrap(), "pooled pixels still reflect the wall");
    r.set_render_experiments(RenderExperiments { puddle_coverage: 0.0, ..contours });
    assert!(!r.road_reflections_active(&f, false), "zero coverage prevents pools regardless of reservoir");
    r.render(&f, &[road]).unwrap();
    assert_eq!(drained, r.read_output().unwrap().unwrap(), "drainage leaves no old RT hits");
    r.set_render_experiments(RenderExperiments { ray_road_reflections: false, ..options });
    r.render(&f, &[road]).unwrap();
    assert_eq!(absent.rgba, r.read_output().unwrap().unwrap().rgba, "live RT off uses SSR without offscreen geometry");
    r.set_render_experiments(RenderExperiments { ray_road_blend: 0.0, ..options });
    r.render(&f, &[road]).unwrap();
    assert_eq!(absent.rgba, r.read_output().unwrap().unwrap().rgba, "zero RT contribution shows the probe");
    r.set_render_experiments(RenderExperiments { ray_road_blend: 0.5, ..options });
    r.render(&f, &[road]).unwrap();
    let mixed = r.read_output().unwrap().unwrap();
    assert_ne!(absent.rgba, mixed.rgba, "partial RT contribution retains geometry");
    assert_ne!(reflected.rgba, mixed.rgba, "partial RT contribution blends into the probe");
    r.set_render_experiments(options);
    r.render(&f, &[road]).unwrap();
    assert_eq!(reflected.rgba, r.read_output().unwrap().unwrap().rgba, "live RT restoration retains the original look");
    for draw in &mut wall_data.draws {
        draw.two_sided = false;
    }
    let single = Instance::new(wall_data.upload(&mut r, "RT single-sided wall"), Mat4::IDENTITY);
    r.set_ray_reflection_instances(&[single]);
    r.render(&f, &[road]).unwrap();
    assert_eq!(
        absent.rgba,
        r.read_output().unwrap().unwrap().rgba,
        "back faces of single-sided surfaces must not reflect"
    );
    r.set_ray_reflection_instances(&[single.with_flipped_winding(true)]);
    r.render(&f, &[road]).unwrap();
    assert_eq!(
        reflected.rgba,
        r.read_output().unwrap().unwrap().rgba,
        "explicit baked winding reverses the kept side without changing transforms"
    );
    let mirrored = Instance::new(single.mesh, Mat4::from_scale(Vec3::new(-1.0, 1.0, 1.0)));
    r.set_ray_reflection_instances(&[mirrored]);
    r.render(&f, &[road]).unwrap();
    assert_eq!(absent.rgba, r.read_output().unwrap().unwrap().rgba, "mirroring transforms retain the authored side");
    r.set_ray_reflection_instances(&[mirrored.with_flipped_winding(true)]);
    r.render(&f, &[road]).unwrap();
    assert_eq!(
        reflected.rgba,
        r.read_output().unwrap().unwrap().rgba,
        "mirroring and explicit winding combine correctly"
    );
    // Cutouts drawn after the wall move ahead of it into the BLAS's non-opaque geometry; wall hits in the
    // opaque geometry must still find the wall's triangles, and the cutout count beside the winding bit
    // must not read as a flip.
    let green = upload(&mut r, [5, 220, 10, 255]);
    let mut mixed = wall_data.clone();
    let mut extra = MeshBuilder::new();
    extra.state(Some(green), BlendMode::AlphaTest, Shading::Prelit);
    let far = Vec3::new(0.0, -400.0, -50.0);
    extra.flat_quad([far, far + Vec3::X, far + Vec3::new(1.0, 0.0, 1.0), far + Vec3::Z], prelit([1.0; 3], 1.0));
    let extra = extra.finish();
    let base = mixed.vertices.len() as u16;
    mixed.draws.extend(
        extra.draws.iter().map(|d| DrawRange { first_index: d.first_index + mixed.indices.len() as u32, ..*d }),
    );
    mixed.indices.extend(extra.indices.iter().map(|i| i + base));
    mixed.vertices.extend(extra.vertices);
    let mixed = Instance::new(mixed.upload(&mut r, "RT single-sided wall after cutouts"), Mat4::IDENTITY);
    r.set_ray_reflection_instances(&[mixed]);
    r.render(&f, &[road]).unwrap();
    assert_eq!(absent.rgba, r.read_output().unwrap().unwrap().rgba, "a cutout count is not a winding flip");
    r.set_ray_reflection_instances(&[mixed.with_flipped_winding(true)]);
    r.render(&f, &[road]).unwrap();
    assert_eq!(reflected.rgba, r.read_output().unwrap().unwrap().rgba, "opaque-geometry hits find their triangles");
    r.destroy_mesh(mixed.mesh);
    r.destroy_mesh(single.mesh);
    for draw in &mut wall_data.draws {
        draw.two_sided = true;
    }
    let moved = Instance::new(wall.mesh, Mat4::from_translation(Vec3::new(30.0, 0.0, 0.0)));
    r.set_ray_reflection_instances(&[moved]);
    r.render(&f, &[road]).unwrap();
    assert_ne!(reflected.rgba, r.read_output().unwrap().unwrap().rgba, "moving instances update the TLAS");
    let clear = upload(&mut r, [220, 10, 5, 0]);
    for draw in &mut wall_data.draws {
        draw.texture = Some(clear);
        draw.blend = BlendMode::AlphaTest;
    }
    // A stationary offscreen fixture can switch power without rebuilding its geometry.
    // The texture alpha masks emission, independently of the opaque base material.
    let mut lamp_data = wall_data.clone();
    for alpha in [0, 255] {
        let pane = upload(&mut r, [90, 60, 30, alpha]);
        for draw in &mut lamp_data.draws {
            draw.texture = Some(pane);
            draw.shading = Shading::WorldEmissive;
            draw.blend = BlendMode::Opaque;
        }
        let mut lamp = Instance::new(lamp_data.upload(&mut r, "RT lamp glass"), Mat4::IDENTITY);
        r.set_ray_reflection_instances(&[lamp]);
        r.render(&f, &[road]).unwrap();
        let unlit = r.read_output().unwrap().unwrap();
        lamp.emission = 3.0;
        r.set_ray_reflection_instances(&[lamp]);
        r.render(&f, &[road]).unwrap();
        let lit = r.read_output().unwrap().unwrap();
        let brighter = lit
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .zip(unlit.rgba.as_chunks::<4>().0)
            .filter(|(on, off)| on[0] > off[0].saturating_add(8))
            .count();
        assert_eq!(brighter > 100, alpha == 255, "mask {alpha}, brighter pixels {brighter}");
        if alpha == 0 {
            assert_eq!(unlit, lit);
        }
        lamp.emission = 0.0;
        r.set_ray_reflection_instances(&[lamp]);
        r.render(&f, &[road]).unwrap();
        assert_eq!(unlit, r.read_output().unwrap().unwrap(), "power changes must clear the previous emission");
        r.destroy_mesh(lamp.mesh);
    }
    let cutout = Instance::new(wall_data.upload(&mut r, "RT transparent cutout"), Mat4::IDENTITY);
    r.set_ray_reflection_instances(&[cutout]);
    r.render(&f, &[road]).unwrap();
    assert_eq!(
        absent.rgba,
        r.read_output().unwrap().unwrap().rgba,
        "transparent texture candidates must not become solid walls"
    );
    r.set_ray_reflection_instances(&[]);
    r.render(&f, &[road]).unwrap();
    assert_eq!(absent.rgba, r.read_output().unwrap().unwrap().rgba, "removed instances leave no history");
    r.destroy_mesh(wall.mesh);
    r.render(&f, &[road]).unwrap();
    assert_eq!(absent.rgba, r.read_output().unwrap().unwrap().rgba, "streamed mesh destruction is safe");
    let green = upload(&mut r, [5, 220, 10, 255]);
    for draw in &mut wall_data.draws {
        draw.texture = Some(green);
        draw.blend = BlendMode::Opaque;
    }
    let replacement = Instance::new(wall_data.upload(&mut r, "RT reused mesh slot"), Mat4::IDENTITY);
    assert_eq!(replacement.mesh, wall.mesh, "the fixture must exercise handle reuse");
    r.set_ray_reflection_instances(&[replacement]);
    r.render(&f, &[road]).unwrap();
    let image = r.read_output().unwrap().unwrap();
    assert!(
        image
            .rgba
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[1] > p[0].saturating_add(15) && p[1] > p[2].saturating_add(15))
            .count()
            > 100,
        "reused slots must upload the new geometry and material"
    );
    check_rt_film_probe(&mut r, &f, road, options);
}

#[test]
#[ignore = "requires a GPU"]
fn enhanced_water_keeps_dry_pixels_and_produces_stable_patches() {
    let _gpu = test_support::serial();
    let mut r = Renderer::headless((128, 128), test_support::options()).unwrap();
    let mut options = RenderExperiments { original_world_materials: true, ..Default::default() };
    r.set_render_experiments(options);
    let asphalt = upload(&mut r, [110, 100, 90, 255]);
    let flat = upload(&mut r, [128, 128, 255, 255]);
    let mask = upload(&mut r, [255; 4]);
    let sky = upload(&mut r, [120, 155, 190, 255]);
    let material = material(&mut r, [asphalt, flat, mask], Some(sky));
    let mesh = quad(&mut r, [-20.0, -20.0, 20.0, 20.0], [255; 4], asphalt, Shading::WorldNormal(material));
    let dry = draw(&mut r, mesh, SurfaceWater::default(), false);
    options.enhanced_wet_surfaces = true;
    r.set_render_experiments(options);
    assert_eq!(dry.rgba, draw(&mut r, mesh, SurfaceWater::default(), false).rgba);
    let water = SurfaceWater { dampness: 1.0, pooling: 1.0, time: 10.0, rain: 1.0, ..Default::default() };
    let pooled = draw(&mut r, mesh, water, false);
    assert_eq!(pooled.rgba, draw(&mut r, mesh, water, false).rgba, "no temporal history or camera dither");
    let film = draw(&mut r, mesh, SurfaceWater { pooling: 0.0, ..water }, false);
    let changed = film
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(pooled.rgba.as_chunks::<4>().0)
        .filter(|(a, b)| a[..3] != b[..3])
        .count();
    assert!(changed > 100, "pooled water must differ from the damp film: {changed}");
    // Screen pixel centres map onto this flat 40 m square. Exclude patch edges
    // where the fragment derivative deliberately widens the shading transition.
    let mut totals = [0_u32; 2];
    let mut matches = [0_u32; 2];
    let pixel = 40.0 / pooled.width as f32;
    for y in 1..pooled.height - 1 {
        for x in 1..pooled.width - 1 {
            let wx = -20.0 + (x as f32 + 0.5) * pixel;
            let wy = 20.0 - (y as f32 + 0.5) * pixel;
            let samples = [(0.0, 0.0), (-pixel, 0.0), (pixel, 0.0), (0.0, -pixel), (0.0, pixel)]
                .map(|(dx, dy)| water.puddle([wx + dx, wy + dy], options.puddle_coverage, options.puddle_scale));
            let expected = usize::from(samples[0] > 0.5);
            if !samples.iter().all(|s| (*s - expected as f32).abs() < 0.001) {
                continue;
            }
            let i = ((y * pooled.width + x) * 4) as usize;
            let visible = pooled.rgba[i..i + 3] != film.rgba[i..i + 3];
            totals[expected] += 1;
            matches[expected] += u32::from(usize::from(visible) == expected);
        }
    }
    for (matched, total) in matches.into_iter().zip(totals) {
        assert!(total > 100 && matched * 100 >= total * 98, "flat contact/render pool agreement {matched}/{total}");
    }
    assert_ne!(
        pooled.rgba,
        draw(&mut r, mesh, SurfaceWater { time: 11.0, ..water }, false).rgba,
        "rain ripples animate"
    );
    let stopped = SurfaceWater { rain: 0.0, ..water };
    assert_eq!(
        draw(&mut r, mesh, stopped, false).rgba,
        draw(&mut r, mesh, SurfaceWater { time: 11.0, ..stopped }, false).rgba,
        "rain ripples stop after rainfall"
    );
    let wall = draw(&mut r, mesh, water, true);
    options.enhanced_wet_surfaces = false;
    r.set_render_experiments(options);
    assert_eq!(wall.rgba, draw(&mut r, mesh, water, true).rgba, "walls retain authored shading");
}

#[test]
#[ignore = "requires a GPU"]
fn wet_road_receives_highlights_from_an_offscreen_light() {
    let _gpu = test_support::serial();
    let mut r = Renderer::headless((128, 128), test_support::options()).unwrap();
    let asphalt = upload(&mut r, [90, 90, 90, 255]);
    let flat = upload(&mut r, [128, 128, 255, 255]);
    let mask = upload(&mut r, [255; 4]);
    let material = material(&mut r, [asphalt, flat, mask], None);
    let mesh = quad(&mut r, [-20.0, -20.0, 20.0, 20.0], [255; 4], asphalt, Shading::WorldNormal(material));
    r.set_local_lights(&[blackbox_gfx::LocalLight {
        position: [0.0, 25.0, 8.0],
        direction: [0.0, -1.0, -0.3],
        range: 60.0,
        outer_cos: 0.2,
        inner_cos: 0.8,
        color: [8.0; 3],
        upper_plane: None,
        casts_shadow: false,
        shadow_exclude: None,
    }]);
    let options = RenderExperiments {
        original_world_materials: true,
        enhanced_wet_surfaces: true,
        local_shadow_count: 0,
        ..Default::default()
    };
    let water = SurfaceWater { dampness: 1.0, pooling: 1.0, ..Default::default() };
    let mut frame = frame();
    frame.camera_position = Vec3::new(0.0, -14.0, 6.0);
    frame.view = glam::camera::rh::view::look_at_mat4(frame.camera_position, Vec3::ZERO, Vec3::Z);
    frame.projection = Projection::PerspectiveInfiniteReverse { fov_y: 0.9, aspect: 1.0, near: 0.1 };
    r.set_surface_water(water);
    r.set_render_experiments(RenderExperiments { local_specular_strength: 0.0, ..options });
    r.render(&frame, &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
    let off = r.read_output().unwrap().unwrap();
    r.set_render_experiments(RenderExperiments { local_specular_strength: 1.0, ..options });
    r.render(&frame, &[Instance::new(mesh, Mat4::IDENTITY)]).unwrap();
    let on = r.read_output().unwrap().unwrap();
    let brighter = on
        .rgba
        .as_chunks::<4>()
        .0
        .iter()
        .zip(off.rgba.as_chunks::<4>().0)
        .filter(|(a, b)| a[0] > b[0].saturating_add(2))
        .count();
    assert!(brighter > 10, "a light outside the view should create a wet-road highlight: {brighter}");
}

#[test]
#[ignore = "requires a GPU"]
fn hybrid_road_reflects_visible_geometry_and_preserves_foreground() {
    use blackbox_gfx_testkit::mesh::{MeshBuilder, prelit};
    let _gpu = test_support::serial();
    let mut r = Renderer::headless((192, 144), test_support::options()).unwrap();
    let black = upload(&mut r, [0, 0, 0, 255]);
    let flat = upload(&mut r, [128, 128, 255, 255]);
    let mask = upload(&mut r, [255; 4]);
    let road = material(&mut r, [black, flat, mask], None);
    let road = quad(&mut r, [-4.0, -4.0, 4.0, 4.0], [255; 4], black, Shading::WorldNormal(road));
    let road = Instance::new(road, Mat4::from_translation(Vec3::new(0.0, 0.0, -0.5)));
    let mut wall = MeshBuilder::new();
    wall.state(None, BlendMode::Opaque, Shading::Prelit);
    wall.flat_quad(
        [Vec3::new(-3.0, 3.0, 0.0), Vec3::new(-3.0, 3.0, 5.0), Vec3::new(3.0, 3.0, 5.0), Vec3::new(3.0, 3.0, 0.0)],
        prelit([0.9, 0.0, 0.0], 1.0),
    );
    let wall = Instance::new(wall.finish().upload(&mut r, "road red reflector"), Mat4::IDENTITY);
    // Glossy draws occupy the matrix prefix; scenery must read the slot region after it.
    // A far-away first transform prevents an incorrect slot-zero read from passing by coincidence.
    let glossy = r.create_glossy_material(&GlossyMaterial::default());
    let marker = quad(&mut r, [-1.0, -1.0, 1.0, 1.0], [255; 4], black, Shading::Glossy(glossy));
    let marker = Instance::new(marker, Mat4::from_translation(Vec3::new(40.0, 0.0, 0.0)));

    let black_cube = [0, 0, 0, 255];
    r.set_environment(Environment::Faces { size: 1, faces: [&black_cube; 6] });
    let eye = Vec3::new(0.0, -5.0, 3.0);
    let mut f = frame();
    f.view = glam::camera::rh::view::look_at_mat4(eye, Vec3::new(0.0, 1.0, 0.5), Vec3::Z);
    f.camera_position = eye;
    f.projection = Projection::PerspectiveInfiniteReverse { fov_y: 1.0, aspect: 192.0 / 144.0, near: 0.1 };
    let options =
        RenderExperiments { original_world_materials: true, enhanced_wet_surfaces: true, ..Default::default() };
    r.set_render_experiments(options);
    r.set_surface_water(SurfaceWater { dampness: 1.0, pooling: 1.0, ..Default::default() });
    r.render(&f, &[marker, road]).unwrap();
    let miss = r.read_output().unwrap().unwrap();
    r.render(&f, &[marker, road, wall]).unwrap();
    let hit = r.read_output().unwrap().unwrap();
    // Below the wall's projected base: only its reflection can add red here.
    let count = (90..140)
        .flat_map(|y| (40..152).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let a = miss.pixel(x, y).unwrap();
            let b = hit.pixel(x, y).unwrap();
            b[0] > a[0].saturating_add(20) && b[0] > b[1].saturating_add(20)
        })
        .count();
    assert!(count > 80, "visible wall must reflect on road: {count}");
    assert_eq!(
        hit.rgba,
        {
            r.render(&f, &[marker, road, wall]).unwrap();
            r.read_output().unwrap().unwrap().rgba
        },
        "no frame history"
    );
    // Screen-space film can reflect even without pools and even when RT hit reuse is off.
    r.set_render_experiments(RenderExperiments {
        puddle_ripples: true,
        ray_road_reflections: false,
        ray_road_screen_reuse: 0.0,
        ..options
    });
    r.set_surface_water(SurfaceWater { dampness: 1.0, ..Default::default() });
    assert!(r.road_reflections_active(&f, false), "screen-space film still needs the redraw");
    assert!(!r.road_reflections_active(&f, true), "no redraw in a capture");
    r.render(&f, &[marker, road]).unwrap();
    let film_miss = r.read_output().unwrap().unwrap();
    r.render(&f, &[marker, road, wall]).unwrap();
    let film_hit = r.read_output().unwrap().unwrap();
    assert!((90..140).any(|y| film_hit.pixel(96, y).unwrap()[0] > film_miss.pixel(96, y).unwrap()[0]));
    r.set_surface_water(SurfaceWater { dampness: 1.0, pooling: 1.0, ..Default::default() });
    r.set_render_experiments(RenderExperiments { enhanced_wet_surfaces: false, ..options });
    r.render(&f, &[marker, road, wall]).unwrap();
    let original = r.read_output().unwrap().unwrap();
    for y in 20..65 {
        for x in 70..120 {
            assert_eq!(hit.pixel(x, y), original.pixel(x, y), "foreground geometry must survive road redraw");
        }
    }
    r.set_render_experiments(options);
    r.render(&f, &[marker, road]).unwrap();
    assert_eq!(miss.rgba, r.read_output().unwrap().unwrap().rgba, "removed objects leave no reflection history");
    let scale = Mat4::from_scale(Vec3::splat(20.0));
    let scene = [marker, road, wall].map(|mut instance| {
        instance.transform = scale * instance.transform;
        instance
    });
    f.camera_position = eye * 20.0;
    f.view = glam::camera::rh::view::look_at_mat4(f.camera_position, Vec3::new(0.0, 20.0, 10.0), Vec3::Z);
    let reflected_red = |image: &RgbaImage| -> u64 {
        (90..140)
            .flat_map(|y| (40..152).map(move |x| (x, y)))
            .map(|(x, y)| {
                let p = image.pixel(x, y).unwrap();
                u64::from(p[0].saturating_sub(p[1]))
            })
            .sum()
    };
    r.set_render_experiments(RenderExperiments { road_reflection_range: 80.0, ..options });
    r.render(&f, &scene).unwrap();
    let short = reflected_red(&r.read_output().unwrap().unwrap());
    r.set_render_experiments(RenderExperiments { road_reflection_range: 320.0, road_reflection_fade: 0.1, ..options });
    r.render(&f, &scene).unwrap();
    let long = reflected_red(&r.read_output().unwrap().unwrap());
    r.set_render_experiments(RenderExperiments { road_reflection_range: 320.0, road_reflection_fade: 0.9, ..options });
    r.render(&f, &scene).unwrap();
    let faded = reflected_red(&r.read_output().unwrap().unwrap());
    assert!(long > short + 500, "longer rays retain distant reflections: {short} -> {long}");
    assert!(faded > short && faded < long, "wide blend softens reflections: {short} < {faded} < {long}");
}
