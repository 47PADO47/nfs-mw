//! Installed previews must release their renderer resources when scenes are replaced.

use super::*;
use crate::app::test_backend::NullBackend;
use crate::frontend::MenuScene;
use blackbox_gfx::GlossyModel;

fn backend() -> NullBackend {
    NullBackend::new(crate::settings::test_caps::native())
        .with_mesh_tracking()
        .with_texture_tracking()
        .with_glossy_tracking()
}

fn assert_closed(scene: &mut dyn Scene, renderer: &mut NullBackend) {
    assert!(!renderer.mesh_labels.is_empty(), "the installed fixture must upload actual meshes");
    assert!(!renderer.glossy_materials.is_empty(), "the installed fixture must allocate materials");
    assert!(renderer.resources.lock().unwrap().textures > 0);
    scene.close(renderer);
    assert!(renderer.mesh_labels.is_empty());
    assert!(renderer.glossy_materials.is_empty());
    let counts = renderer.resources.lock().unwrap();
    assert_eq!(counts.textures, 0);
    let destroyed = (counts.mesh_destructions, counts.texture_destructions, counts.glossy_destructions);
    assert!(destroyed.0 > 0 && destroyed.1 > 0 && destroyed.2 > 0);
    drop(counts);
    scene.close(renderer);
    let counts = renderer.resources.lock().unwrap();
    assert_eq!(destroyed, (counts.mesh_destructions, counts.texture_destructions, counts.glossy_destructions));
}

#[test]
#[ignore = "needs installed cars selected by NFSMW_GAME_DIR"]
fn installed_car_preview_close_releases_meshes_textures_and_materials_once() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    let model = nfsmw_data::car::load(&dir, "BMWM3GTR", &options).unwrap();
    let mut car = CarScene::new(model, 0.0).with_source(dir, options);
    car.set_car_shading(CarShading::Original);
    let mut renderer = backend();
    car.init(&mut renderer).unwrap();
    assert_closed(&mut car, &mut renderer);
}

#[test]
#[ignore = "needs installed frontend room and car selected by NFSMW_GAME_DIR"]
fn installed_menu_preview_applies_initial_and_live_shading_and_releases_room_once() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let mut menu = MenuScene::new(Some(dir));
    menu.set_car_shading(CarShading::Original);
    let mut renderer = backend();
    menu.init(&mut renderer).unwrap();
    menu.settle(&mut renderer);
    assert!(renderer.glossy_materials.values().all(|m| m.model == GlossyModel::Shadowed));
    let initial_meshes = renderer.mesh_labels.len();
    menu.set_car_shading(CarShading::OriginalUnshadowed);
    menu.update(&mut renderer, &ActionState::default(), 1.0 / 240.0);
    assert_eq!(renderer.mesh_labels.len(), initial_meshes);
    assert!(renderer.glossy_materials.values().all(|m| m.model == GlossyModel::VertexLit));
    assert_closed(&mut menu, &mut renderer);
}

#[test]
#[ignore = "needs installed paint definitions"]
fn installed_paint_previews_isolate_finish_response_and_keep_camera_and_resources() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    let model = nfsmw_data::car::load(&dir, "CARRERAGT", &options).unwrap();
    let mut car = CarScene::new(model, 35.0).with_source(dir, options);
    car.set_car_shading(CarShading::Glossy);
    let mut renderer = backend();
    car.init(&mut renderer).unwrap();
    let meshes = renderer.mesh_labels.len();
    let yaw = car.camera.yaw;
    for name in ["MATTE01_PAINT", "GLOSS_L1_COLOR01", "CHROME01_PAINT"] {
        commands::run(&mut car, &mut renderer, "paint", &[name, "C04430"]).unwrap().unwrap();
        assert_eq!(car.camera.yaw, yaw);
        assert_eq!(car.model.paint.as_ref().unwrap().rgb, [192, 68, 48]);
        assert_eq!(renderer.mesh_labels.len(), meshes);
        let surfaced: Vec<_> = renderer.glossy_materials.values().filter(|m| m.surface.is_some()).collect();
        assert!(!surfaced.is_empty());
        let paint_handle = car.model.paint.as_ref().unwrap().light_material.unwrap();
        let paint_material = super::paint_surface::response(car.model.paint.as_ref().unwrap()).unwrap();
        assert!(surfaced.iter().any(|m| m.surface == Some(paint_material)));
        println!("{name} {paint_handle:08X}: {paint_material:?}");
    }
    let before = car.model.paint.clone();
    assert!(commands::run(&mut car, &mut renderer, "paint", &["NOT_A_PAINT"]).unwrap().is_err());
    assert_eq!(car.model.paint, before);
    assert_closed(&mut car, &mut renderer);
}

fn empty_model(name: &str) -> CarModel {
    CarModel {
        driving_lods: Default::default(),
        indicators: None,
        flare_profiles: Default::default(),
        name: name.into(),
        car_type: None,
        solids: HashMap::new(),
        placements: Vec::new(),
        textures: HashMap::new(),
        swaps: Default::default(),
        paint: None,
        finishes: Default::default(),
        vinyl: None,
        window_tint_material: None,
        paintable: false,
        light_materials: HashMap::new(),
        floor_height: 0.0,
        corners: None,
        wheel_setup: None,
    }
}

#[test]
fn only_another_car_is_a_camera_cut() {
    let mut renderer = backend();
    let mut car = CarScene::new(empty_model("A"), 0.0);
    car.init(&mut renderer).unwrap();
    assert!(car.frame(1.0).0.camera_cut, "a scene starts with a cut");
    let number = car.car;
    car.redress_model(&mut renderer, empty_model("A"));
    assert!(!car.frame(1.0).0.camera_cut, "other parts on the same car keep the picture");
    assert_ne!(car.car, number, "the new parts must not take over the motion of the old ones");
    car.replace_model(&mut renderer, empty_model("B"));
    assert!(car.frame(1.0).0.camera_cut);
    // Another upload of the car on show takes its place, with the cut that one still had pending.
    let mut next = CarScene::new(empty_model("B"), 0.0);
    assert_ne!(next.car, car.car);
    next.continue_show(&mut renderer, car.pending_cut());
    assert!(!next.frame(1.0).0.camera_cut);
    car.reshow(&mut renderer);
    next.continue_show(&mut renderer, car.pending_cut());
    assert!(next.frame(1.0).0.camera_cut);
}

fn vinyl(size: u32, fill: u8) -> std::sync::Arc<blackbox_tpk::Texture> {
    let paint = nfsmw_data::car::Paint { name: String::new(), rgb: [fill; 3], gloss: 0, light_material: None };
    let data = vec![fill; (size * size * 4) as usize];
    std::sync::Arc::new(blackbox_tpk::Texture { width: size, height: size, data, ..paint.texture("VINYL") })
}

/// A car without geometry whose paint surfaces are painted `rgb` under `vinyl`.
fn painted(rgb: [u8; 3], vinyl: &std::sync::Arc<blackbox_tpk::Texture>, other: &str) -> CarModel {
    let paint = nfsmw_data::car::Paint { name: "GLOSS".into(), rgb, gloss: 0, light_material: Some(1) };
    let names = ["CAR_SKIN1", "GLOBAL_SKIN1", "SPOILER_SKIN1", other];
    let textures = names.map(|name| paint.texture(name)).map(|t| (t.name_hash, t));
    CarModel {
        textures: textures.into(),
        paint: Some(paint),
        paintable: true,
        finishes: Default::default(),
        vinyl: Some(std::sync::Arc::clone(vinyl)),
        ..empty_model("CAR")
    }
}

#[test]
fn another_dress_uploads_only_the_textures_it_changes() {
    let handles = |renderer: &NullBackend| {
        let mut live: Vec<_> = renderer.texture_labels.clone().into_iter().map(|(h, label)| (label, h)).collect();
        live.sort();
        live
    };
    let mut renderer = backend();
    let flames = vinyl(8, 100);
    let mut car = CarScene::new(painted([1, 2, 3], &flames, "GRILLE"), 0.0);
    car.init(&mut renderer).unwrap();
    let first = handles(&renderer);
    assert_eq!(first.len(), 3, "the paint surfaces share one picture: {first:?}");
    let skin = car.materials.as_ref().unwrap().texture(blackbox_hash::bstring_hash("CAR_SKIN1"));
    assert_eq!(skin, car.materials.as_ref().unwrap().texture(blackbox_hash::bstring_hash("GLOBAL_SKIN1")));

    car.redress_model(&mut renderer, painted([1, 2, 3], &flames, "GRILLE"));
    assert_eq!((handles(&renderer), renderer.texture_replacements), (first.clone(), 0), "nothing changed");

    // Another colour paints the same texture again; the plain spoiler paint is a small texture of its own.
    car.redress_model(&mut renderer, painted([9, 9, 9], &flames, "GRILLE"));
    assert_eq!(renderer.texture_replacements, 1);
    assert_eq!(car.materials.as_ref().unwrap().texture(blackbox_hash::bstring_hash("CAR_SKIN1")), skin);

    // Another vinyl of that size too; one of another size needs another texture, and the old one is freed.
    car.redress_model(&mut renderer, painted([9, 9, 9], &vinyl(8, 50), "GRILLE"));
    assert_eq!(renderer.texture_replacements, 2);
    car.redress_model(&mut renderer, painted([9, 9, 9], &vinyl(16, 50), "BADGE"));
    assert_eq!((handles(&renderer).len(), renderer.texture_replacements), (3, 2));
    assert!(!renderer.texture_labels.contains_key(&skin.unwrap()));
    car.close(&mut renderer);
    assert!(renderer.texture_labels.is_empty() && renderer.glossy_materials.is_empty());
}

#[test]
#[ignore = "needs an installed car selected by NFSMW_GAME_DIR"]
fn installed_steps_keep_the_meshes_and_materials_they_do_not_change() {
    use nfsmw_data::car::customization::{Category, Inventory, Selection};
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    let catalog = Inventory::load(&dir).unwrap().catalog(&dir, "COBALTSS").unwrap();
    let cache = nfsmw_data::car::PreviewCache::default();
    let mut selection = Selection::default();
    selection.parts[Category::Vinyl as usize] = Some(catalog.choices[Category::Vinyl as usize][0].hash);
    let load = |selection: &Selection, rgb| {
        let mut model = cache.load(&dir, "COBALTSS", &options, selection).unwrap();
        model.set_body_color(rgb).unwrap();
        model
    };
    let drawn = |car: &CarScene| car.instances.iter().map(|i| i.mesh).collect::<std::collections::HashSet<_>>();
    for shading in [CarShading::GlossyLamps, CarShading::Original] {
        let mut renderer = backend().with_normal_tracking();
        let mut car = CarScene::new(load(&selection, [200, 20, 20]), 0.0);
        car.set_car_shading(shading);
        car.init(&mut renderer).unwrap();
        let (first, materials) = (drawn(&car), renderer.glossy_materials.clone());
        car.redress_model(&mut renderer, load(&selection, [20, 20, 200]));
        assert_eq!(drawn(&car), first, "a colour changes no mesh");
        assert_eq!(renderer.glossy_materials, materials);
        assert_eq!(renderer.texture_replacements, 1);

        let mut spoiler = selection.clone();
        spoiler.parts[Category::Spoiler as usize] = Some(catalog.choices[Category::Spoiler as usize][0].hash);
        car.redress_model(&mut renderer, load(&spoiler, [20, 20, 200]));
        let next = drawn(&car);
        let added = next.difference(&first).count();
        assert!((1..=4).contains(&added), "{added} of {} meshes are new for a spoiler", next.len());
        assert_eq!(renderer.texture_replacements, 1, "the skin stays");
        // What the car ends up with is what a car uploaded that way from the start has.
        let mut fresh = backend().with_normal_tracking();
        let mut whole = CarScene::new(load(&spoiler, [20, 20, 200]), 0.0);
        whole.set_car_shading(shading);
        whole.init(&mut fresh).unwrap();
        let labels = |renderer: &NullBackend| {
            let mut labels: Vec<_> =
                renderer.mesh_labels.values().chain(renderer.texture_labels.values()).cloned().collect();
            labels.sort();
            labels
        };
        assert_eq!(labels(&renderer), labels(&fresh));
        assert_eq!(renderer.glossy_materials.len(), fresh.glossy_materials.len());
        assert_eq!(car.instances.len(), whole.instances.len());
        assert_closed(&mut car, &mut renderer);
    }
}
