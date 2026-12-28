//! Installed preview reuse and resource ownership, without submitting a GPU frame.

use super::*;
use crate::app::test_backend::NullBackend;
use crate::settings::CarShading;
use blackbox_gfx::{GlossyModel, MeshHandle, Shading};
use game_install::GameDir;
use std::collections::HashSet;

fn setup() -> (GarageBackdrop, NullBackend) {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("installed car assets")).unwrap();
    let mut backdrop = GarageBackdrop::new(dir);
    backdrop.set_car_shading(CarShading::Original);
    let renderer = NullBackend::new(crate::settings::test_caps::native())
        .with_mesh_tracking()
        .with_texture_tracking()
        .with_glossy_tracking()
        .with_normal_tracking();
    (backdrop, renderer)
}

fn show(backdrop: &mut GarageBackdrop, renderer: &mut NullBackend, selection: &Selection) {
    if backdrop.restore_preview(renderer, selection) {
        return;
    }
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    let mut model = nfsmw_data::car::load_customized(
        backdrop.scene.dir.as_ref().unwrap(),
        &selection.car,
        &options,
        &selection.parts,
    )
    .unwrap();
    if let Some(color) = selection.color {
        model.set_body_color(color).unwrap();
    }
    backdrop.show_preview(renderer, selection, model, options).unwrap();
}

fn car_meshes(backdrop: &GarageBackdrop) -> HashSet<MeshHandle> {
    backdrop.scene.car.as_ref().unwrap().snapshot(16.0 / 9.0).1.iter().map(|part| part.mesh).collect()
}

#[test]
#[ignore = "requires installed car and frontend room assets"]
fn batch12_parked_previews_reuse_handles_evict_oldest_and_close_once() {
    let (mut backdrop, mut renderer) = setup();
    let a = Selection { car: "BMWM3GTR".into(), ..Default::default() };
    let b = Selection { car: "CARRERAGT".into(), ..Default::default() };
    show(&mut backdrop, &mut renderer, &a);
    let a_meshes = car_meshes(&backdrop);
    let a_textures: HashSet<_> = renderer.texture_labels.keys().copied().collect();
    show(&mut backdrop, &mut renderer, &b);
    let b_meshes = car_meshes(&backdrop);
    let b_textures: HashSet<_> = renderer.texture_labels.keys().filter(|h| !a_textures.contains(*h)).copied().collect();
    assert!(a_meshes.is_disjoint(&b_meshes));
    assert!(!b_textures.is_empty(), "the second scene owns separate textures, including repeated names");
    let meshes = renderer.mesh_labels.clone();
    let textures = renderer.texture_labels.clone();
    let materials = renderer.glossy_materials.clone();
    assert!(backdrop.restore_preview(&mut renderer, &a));
    assert_eq!(car_meshes(&backdrop), a_meshes, "A to B to A reuses the original uploaded car");
    assert_eq!(renderer.mesh_labels, meshes);
    assert_eq!(renderer.texture_labels, textures);
    assert_eq!(renderer.glossy_materials, materials);

    let c = Selection { color: Some([180, 50, 30]), ..b.clone() };
    let d = Selection { color: Some([20, 60, 180]), ..b.clone() };
    show(&mut backdrop, &mut renderer, &c);
    let c_meshes = car_meshes(&backdrop);
    show(&mut backdrop, &mut renderer, &d);
    assert_eq!(backdrop.previews.parked.len(), PARKED_LIMIT);
    assert!(!backdrop.restore_preview(&mut renderer, &b), "B is the least recently used preview");
    assert!(b_meshes.iter().all(|h| !renderer.mesh_labels.contains_key(h)));
    assert!(b_textures.iter().all(|h| !renderer.texture_labels.contains_key(h)));
    assert!(a_meshes.iter().chain(&c_meshes).all(|h| renderer.mesh_labels.contains_key(h)));
    assert!(car_meshes(&backdrop).iter().all(|h| renderer.mesh_labels.contains_key(h)));
    assert!(backdrop.restore_preview(&mut renderer, &a), "evicting B leaves A's shared-name resources valid");
    assert_eq!(car_meshes(&backdrop), a_meshes);

    backdrop.close(&mut renderer);
    assert!(renderer.mesh_labels.is_empty());
    assert!(renderer.texture_labels.is_empty());
    assert!(renderer.glossy_materials.is_empty());
    let counts = renderer.resources.lock().unwrap();
    let destroyed = (counts.mesh_destructions, counts.texture_destructions, counts.glossy_destructions);
    assert_eq!(counts.textures, 0);
    drop(counts);
    backdrop.close(&mut renderer);
    let counts = renderer.resources.lock().unwrap();
    assert_eq!(destroyed, (counts.mesh_destructions, counts.texture_destructions, counts.glossy_destructions));
    assert!(backdrop.previews.current.is_none() && backdrop.previews.parked.is_empty());
}

#[test]
#[ignore = "requires installed car and frontend room assets"]
fn batch12_restored_preview_uses_current_shading_backroom_and_camera_cut() {
    let (mut backdrop, mut renderer) = setup();
    let a = Selection { car: "BMWM3GTR".into(), ..Default::default() };
    let b = Selection { car: "CARRERAGT".into(), ..Default::default() };
    show(&mut backdrop, &mut renderer, &a);
    let a_meshes = car_meshes(&backdrop);
    backdrop.frame(16.0 / 9.0);
    show(&mut backdrop, &mut renderer, &b);
    backdrop.set_stage(&mut renderer, GarageStage::Backroom).unwrap();
    backdrop.show_camera("customize_customizeparts_260");
    backdrop.update(&mut renderer, &crate::input::ActionState::default(), 10.0);
    let shared_rig = backdrop.scene.rig.clone();
    let pose = backdrop.scene.rig.pose();
    backdrop.set_car_shading(CarShading::OriginalUnshadowed);
    renderer.lighting_rig = None;
    assert!(backdrop.restore_preview(&mut renderer, &a));
    assert_eq!(backdrop.scene.rig.pose(), pose, "restoring a model keeps the shared stage mover");
    assert_eq!(shared_rig.pose(), pose, "the original handle still owns the same mover");
    assert_ne!(car_meshes(&backdrop), a_meshes, "a changed material mode refreshes a parked car on return");
    for mesh in car_meshes(&backdrop) {
        for draw in &renderer.mesh_draws[&mesh] {
            if let Shading::Glossy(handle) = draw.shading {
                assert_eq!(renderer.glossy_materials[&handle].model, GlossyModel::VertexLit);
            }
        }
    }
    let rig = renderer.lighting_rig.expect("the restored car puts back its light rig");
    assert_eq!(rig.lights, crate::scenes::car::original_lighting::backroom(1.0).lights);
    assert!(backdrop.frame(16.0 / 9.0).0.camera_cut);
    assert!(!backdrop.frame(16.0 / 9.0).0.camera_cut);
    backdrop.close(&mut renderer);
}

#[test]
#[ignore = "requires installed car and frontend room assets"]
fn batch12_restored_preview_keeps_its_own_fallback_orbit_rest_and_intro() {
    let (mut backdrop, mut renderer) = setup();
    let a = Selection { car: "BMWM3GTR".into(), ..Default::default() };
    let b = Selection { car: "CARRERAGT".into(), ..Default::default() };
    show(&mut backdrop, &mut renderer, &a);
    // Model the existing fallback used when an install has no authored stage-camera poses.
    backdrop.scene.rig.reset();
    backdrop.scene.rest = (0.3, 7.0);
    backdrop.scene.intro = 0.1;
    backdrop.scene.update_car(&mut renderer, 0.05);
    let a_orbit = (backdrop.scene.rest, backdrop.scene.intro);
    let a_eye = backdrop.frame(16.0 / 9.0).0.camera_position;
    show(&mut backdrop, &mut renderer, &b);
    backdrop.scene.rest = (1.1, 11.0);
    backdrop.scene.intro = 0.25;
    backdrop.scene.update_car(&mut renderer, 0.03);
    let b_orbit = (backdrop.scene.rest, backdrop.scene.intro);
    let b_eye = backdrop.frame(16.0 / 9.0).0.camera_position;
    assert_ne!(a_eye, b_eye);

    assert!(backdrop.restore_preview(&mut renderer, &a));
    assert!(backdrop.scene.rig.pose().is_none(), "the cache does not create a replacement stage mover");
    assert_eq!((backdrop.scene.rest, backdrop.scene.intro), a_orbit);
    assert_eq!(backdrop.frame(16.0 / 9.0).0.camera_position, a_eye);
    backdrop.scene.update_car(&mut renderer, 0.05);
    let continued_intro = backdrop.scene.intro;
    assert!((continued_intro - (a_orbit.1 + 0.05)).abs() < 0.00001);
    assert!(backdrop.restore_preview(&mut renderer, &b));
    assert_eq!((backdrop.scene.rest, backdrop.scene.intro), b_orbit);
    assert_eq!(backdrop.frame(16.0 / 9.0).0.camera_position, b_eye);
    assert!(backdrop.restore_preview(&mut renderer, &a));
    assert_eq!(backdrop.scene.intro, continued_intro, "a later visit resumes the latest parked progress");
    backdrop.close(&mut renderer);
}

#[test]
#[ignore = "requires installed garage model and stage"]
fn batch17_garage_idle_and_nonvisual_choices_reuse_shadow_submission() {
    let (mut backdrop, renderer) = setup();
    let mut renderer = renderer.with_reflection_tracking();
    let mut selection = Selection { car: "BMWM3GTR".into(), ..Default::default() };
    show(&mut backdrop, &mut renderer, &selection);
    let input = crate::input::ActionState::default();
    backdrop.update(&mut renderer, &input, 10.0);
    backdrop.update(&mut renderer, &input, 0.0);
    let submissions = renderer.shadow_updates;
    selection.gauges.needle = Some([40, 150, 210]);
    assert!(backdrop.restore_preview(&mut renderer, &selection));
    for _ in 0..5 {
        backdrop.update(&mut renderer, &input, 0.0);
    }
    assert_eq!(renderer.shadow_updates, submissions, "nonvisual edits and idle frames retain casters");
    backdrop.preview_pending(true);
    backdrop.update(&mut renderer, &input, 0.0);
    assert!(renderer.shadow_casters.is_none());
    backdrop.preview_pending(false);
    backdrop.update(&mut renderer, &input, 0.0);
    assert!(renderer.shadow_updates > submissions, "unhiding must restore casters");
    backdrop.close(&mut renderer);
}

#[test]
#[ignore = "requires installed frontend rooms and camera collections"]
fn pass_b_customization_return_keeps_pose_then_moves_to_my_cars_without_intro() {
    let (mut backdrop, mut renderer) = setup();
    backdrop.set_stage(&mut renderer, GarageStage::Cars).unwrap();
    backdrop.show_camera("mycarsmanager");
    backdrop.scene.rig.advance(20.0);
    backdrop.scene.rig.advance(20.0);
    for _ in 0..2 {
        backdrop.set_stage(&mut renderer, GarageStage::Customization).unwrap();
        backdrop.show_camera("customize_rims");
        backdrop.scene.rig.advance(20.0);
        backdrop.scene.rig.advance(20.0);
        let before = backdrop.scene.rig.pose().unwrap();
        backdrop.set_stage(&mut renderer, GarageStage::Cars).unwrap();
        assert_eq!(backdrop.scene.rig.pose(), Some(before), "return must not jump to main-menu intro entry");
        backdrop.show_camera("mycarsmanager");
        assert_eq!(backdrop.scene.rig.pose(), Some(before), "screen retarget starts at retained pose");
        let dir = backdrop.scene.dir.as_ref().unwrap();
        let goal = nfsmw_data::frontend_camera::PoseBook::load(dir).unwrap().screen("mycarsmanager").unwrap();
        backdrop.scene.rig.advance(20.0);
        let wanted = crate::frontend::camera_pose::CameraPose::from_angle(&goal);
        assert!((backdrop.scene.rig.pose().unwrap().eye() - wanted.eye()).length() < 0.001);
        let settled = backdrop.scene.rig.pose();
        backdrop.set_stage(&mut renderer, GarageStage::Cars).unwrap();
        backdrop.show_camera("mycarsmanager");
        assert_eq!(backdrop.scene.rig.pose(), settled, "repeat refresh must not restart movement");
    }
    backdrop.close(&mut renderer);
}

#[test]
#[ignore = "requires installed car and frontend room assets"]
fn a_shown_assembly_is_kept_for_a_step_that_changes_no_part_or_colour() {
    let (mut backdrop, mut renderer) = setup();
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    let dir = backdrop.scene.dir.clone().unwrap();
    let shown = Selection { car: "BMWM3GTR".into(), ..Default::default() };
    let model = nfsmw_data::car::load_customized(&dir, &shown.car, &options, &shown.parts).unwrap();
    assert!(!backdrop.shows_assembly(&shown), "nothing is shown yet");
    backdrop.show_assembly(&mut renderer, &shown, model, options.clone()).unwrap();
    assert!(backdrop.shows_assembly(&shown));
    // A HUD colour does not change the car; a body colour does.
    let mut hud = shown.clone();
    hud.gauges.backing = Some([10, 20, 30]);
    assert!(backdrop.shows_assembly(&hud));
    let painted = Selection { color: Some([200, 10, 10]), ..shown.clone() };
    assert!(!backdrop.shows_assembly(&painted));
    // A car shown any other way is not an assembly the backdrop knows.
    let model = nfsmw_data::car::load_customized(&dir, &shown.car, &options, &shown.parts).unwrap();
    backdrop.show_model(&mut renderer, model, options.clone()).unwrap();
    assert!(!backdrop.shows_assembly(&shown));
    let model = nfsmw_data::car::load_customized(&dir, &shown.car, &options, &shown.parts).unwrap();
    backdrop.show_assembly(&mut renderer, &shown, model, options).unwrap();
    backdrop.close(&mut renderer);
    assert!(!backdrop.shows_assembly(&shown), "a closed backdrop shows nothing");
}

#[test]
#[ignore = "requires installed car and frontend room assets"]
fn a_step_on_the_same_car_keeps_the_picture_and_the_room_reflection() {
    use blackbox_gfx::RenderBackend;
    let (mut backdrop, renderer) = setup();
    let mut renderer = renderer.with_reflection_tracking();
    let mut graphics = *renderer.graphics();
    graphics.reflections = blackbox_gfx::ReflectionQuality::High;
    renderer.apply_graphics(&graphics);
    // What the first frame after a step tells the renderer: a camera cut, and how many room faces to capture.
    fn step(backdrop: &mut GarageBackdrop, renderer: &mut NullBackend) -> (bool, u32) {
        backdrop.update(renderer, &crate::input::ActionState::default(), 1.0 / 60.0);
        let refresh = renderer.reflection.as_ref().expect("the room is reflected").refresh;
        (backdrop.frame(16.0 / 9.0).0.camera_cut, u32::from(refresh))
    }
    let stock = Selection { car: "BMWM3GTR".into(), ..Default::default() };
    let painted = Selection { color: Some([200, 10, 10]), ..stock.clone() };
    let other = Selection { car: "CARRERAGT".into(), ..Default::default() };
    // My Cars keeps the uploaded previews.
    show(&mut backdrop, &mut renderer, &stock);
    let (cut, faces) = step(&mut backdrop, &mut renderer);
    assert!(cut && faces != 0, "the garage opens with a cut and captures its room once");
    show(&mut backdrop, &mut renderer, &painted);
    assert_eq!(step(&mut backdrop, &mut renderer), (false, 0));
    assert!(backdrop.restore_preview(&mut renderer, &stock));
    assert_eq!(step(&mut backdrop, &mut renderer), (false, 0), "back to a parked preview of the same car");
    show(&mut backdrop, &mut renderer, &other);
    assert_eq!(step(&mut backdrop, &mut renderer), (true, 0), "another car is a cut; the room has not changed");
    assert!(backdrop.restore_preview(&mut renderer, &painted));
    assert_eq!(step(&mut backdrop, &mut renderer), (true, 0));
    backdrop.close(&mut renderer);

    // An auto shop rebuilds the car on show.
    let dir = backdrop.scene.dir.clone().unwrap();
    let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
    for (selection, cut) in [(&stock, true), (&painted, false), (&stock, false), (&other, true)] {
        let mut model = nfsmw_data::car::load(&dir, &selection.car, &options).unwrap();
        if let Some(color) = selection.color {
            model.set_body_color(color).unwrap();
        }
        backdrop.show_assembly(&mut renderer, selection, model, options.clone()).unwrap();
        assert_eq!(step(&mut backdrop, &mut renderer).0, cut, "{selection:?}");
        assert_eq!(step(&mut backdrop, &mut renderer), (false, 0));
    }
    backdrop.close(&mut renderer);
}
