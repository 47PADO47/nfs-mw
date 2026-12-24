//! Changing shared models with the world open: only the changed ones are uploaded, and the old ones live until no tile draws them.

use super::super::shadow_tests::fixture;
use super::*;
use crate::app::test_backend::NullBackend;
use crate::modding::content::replace::tests::pack;
use crate::scenes::world::resident::mesh_lifetime_tests::solid;

/// The indices of the shared sets the tests add: one with the model that the replacements change, and one without.
const SHARED: usize = 4;
const OTHER: usize = 5;

/// The hash of the model that changes, which the replacements name.
fn stock() -> u32 {
    blackbox_hash::bstring_hash("XT_STOCK")
}

/// Replacements that change the model.
fn replacements() -> Option<Arc<Active>> {
    Some(Arc::new(pack()))
}

/// A shared set with a model called `name` and one that never changes.
fn set(name: &str, height: f32) -> SectionData {
    let mut changing = solid(name, stock());
    changing.bounds_max[2] = height;
    SectionData {
        index: SHARED,
        shared: false,
        solids: vec![changing, solid("same", 2)],
        textures: Vec::new(),
        decoded: Vec::new(),
        finer: Vec::new(),
        anims: Vec::new(),
        scrolls: Vec::new(),
        scenery: Vec::new(),
        spawners: Vec::new(),
        emitters: Vec::new(),
        collision: Vec::new(),
        prepared: None,
    }
}

/// A world whose shared set is up, read with the replacements 1.
fn world() -> (Residency, NullBackend) {
    let (mut residency, _) = fixture();
    let mut renderer = NullBackend::new(crate::settings::test_caps::native()).with_mesh_tracking();
    let mut section = residency.sections[0].clone();
    (section.center, section.radius) = ([0.0; 2], 0.0);
    assert!(!section.is_spatial());
    residency.sections.extend([section.clone(), section]);
    residency.mod_base = residency.sections.len();
    let other = SectionData { index: OTHER, solids: vec![solid("else", 3)], ..set("", 1.0) };
    let sets = [set("old", 1.0), other];
    residency.shared.upload_meshes(&mut renderer, &sets[0], &SectionResources::default());
    residency.shared_models.note_base(&sets, None);
    residency.refresh.clear();
    (residency, renderer)
}

#[test]
fn only_the_changed_model_is_uploaded_and_the_old_one_lives_until_the_tiles_are_here() {
    let (mut residency, mut renderer) = world();
    let (old, same) = (residency.shared.meshes[&stock()].0, residency.shared.meshes[&2].0);
    assert!(residency.read_shared_models(replacements()), "the tiles wait for the models");
    assert_eq!(residency.shared_models.waiting, HashSet::from([SHARED]), "the other set has no model that changes");
    residency.advance_shared_models(&mut renderer);
    assert!(residency.refresh.is_empty(), "nothing is here yet");
    residency.receive_shared_again(SHARED, Some(set("new", 2.0)));
    residency.advance_shared_models(&mut renderer);
    let new = residency.shared.meshes[&stock()].0;
    assert_eq!(renderer.mesh_labels[&new], "new");
    assert_eq!(residency.shared.meshes[&2].0, same, "a model that is the same stays as it is");
    assert!(renderer.mesh_labels.contains_key(&old), "the tiles still draw it");
    assert!(!residency.refresh.is_empty(), "the tiles come again");
    assert!(residency.take_shared_change());
    assert!(!residency.take_shared_change(), "told once");
    residency.advance_shared_models(&mut renderer);
    assert!(renderer.mesh_labels.contains_key(&old));
    residency.refresh.clear();
    residency.advance_shared_models(&mut renderer);
    assert!(!renderer.mesh_labels.contains_key(&old), "no tile draws it any more");
}

#[test]
fn the_same_replacements_and_a_session_read_nothing_again() {
    let (mut residency, _) = world();
    assert!(!residency.read_shared_models(None), "the models were read with these");
    residency.lockstep = true;
    assert!(!residency.read_shared_models(replacements()));
}

#[test]
fn a_change_while_the_sets_are_on_their_way_reads_them_once_more() {
    let (mut residency, mut renderer) = world();
    assert!(residency.read_shared_models(replacements()));
    assert!(residency.read_shared_models(replacements()));
    residency.receive_shared_again(SHARED, Some(set("between", 2.0)));
    residency.advance_shared_models(&mut renderer);
    assert_eq!(
        renderer.mesh_labels[&residency.shared.meshes[&stock()].0],
        "old",
        "what was read for the first is not used"
    );
    residency.receive_shared_again(SHARED, Some(set("last", 3.0)));
    residency.advance_shared_models(&mut renderer);
    assert_eq!(renderer.mesh_labels[&residency.shared.meshes[&stock()].0], "last");
}

#[test]
fn a_set_that_cannot_be_read_leaves_the_models_and_still_refreshes_the_tiles() {
    let (mut residency, mut renderer) = world();
    residency.read_shared_models(replacements());
    residency.receive_shared_again(SHARED, None);
    residency.advance_shared_models(&mut renderer);
    assert_eq!(renderer.mesh_labels[&residency.shared.meshes[&stock()].0], "old");
    assert!(!residency.refresh.is_empty());
}

#[test]
fn a_model_that_cannot_be_uploaded_keeps_the_one_that_is_there() {
    let (mut residency, mut renderer) = world();
    let old = residency.shared.meshes[&stock()].0;
    residency.read_shared_models(replacements());
    let mut broken = set("broken", 2.0);
    broken.solids[0].indices.clear();
    residency.receive_shared_again(SHARED, Some(broken));
    residency.advance_shared_models(&mut renderer);
    residency.refresh.clear();
    residency.advance_shared_models(&mut renderer);
    assert_eq!(residency.shared.meshes[&stock()].0, old);
    assert!(renderer.mesh_labels.contains_key(&old));
}
