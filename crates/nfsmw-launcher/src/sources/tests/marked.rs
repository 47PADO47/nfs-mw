use super::*;
use crate::sources::{
    batch::Batch,
    selection::{Catalog, Selection, Status},
};

fn list(ids: &[&str]) -> Listing {
    let mods = ids
        .iter()
        .map(|&id| {
            let mut item = request(PathBuf::new(), b"sample").entry;
            item.id = id.into();
            item.name = format!("Sample {id}");
            item
        })
        .collect();
    Listing { snapshot: snapshot(), mods }
}

#[test]
fn filtered_marks_keep_hidden_roots_and_share_their_requirements() {
    let mut list = list(&["one", "two", "shared", "base", "other"]);
    for i in [0, 1] {
        list.mods[i].dependencies.insert("shared".into(), "^1".into());
    }
    list.mods[2].dependencies.insert("base".into(), "*".into());
    let library = crate::library::Library::default();
    let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
    let mut marks = Selection::default();
    catalog.toggle(&mut marks, 0).unwrap();
    assert_eq!(marks.order, [3, 2, 0]);
    assert!(catalog.toggle(&mut marks, 2).unwrap_err().contains("Needed by"));
    assert!(catalog.select_all(&mut marks, &[1, 4]).is_empty());
    assert_eq!(marks.order, [4, 3, 2, 0, 1]);
    catalog.clear_visible(&mut marks, &[0, 4]).unwrap();
    assert_eq!(marks.order, [3, 2, 1]);
    assert_eq!(marks.needed_by[&2], 1);
    catalog.toggle(&mut marks, 1).unwrap();
    assert!(marks.order.is_empty());
}

#[test]
fn automatic_marks_skip_code_missing_games_installed_and_conflicts_in_both_directions() {
    let place = Place::new("source-select-all");
    write_mod(&place.mods().join("old"), "old", "[conflicts]\nreverse='*'");
    std::fs::write(place.config(), "[mods]\nmode='all'").unwrap();
    let library = place.read();
    let mut list = list(&["old", "manual", "carbon", "usescarbon", "first", "second", "direct", "reverse", "fresh"]);
    list.mods[1].code = true;
    list.mods[2].installs.insert("nfsc".into(), json!({}));
    list.mods[3].dependencies.insert("carbon".into(), "*".into());
    list.mods[4].conflicts.insert("second".into(), "*".into());
    list.mods[6].conflicts.insert("old".into(), "*".into());
    let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
    let mut marks = Selection::default();
    let skipped = catalog.select_all(&mut marks, &[0, 1, 2, 3, 4, 5, 6, 7, 8]);
    assert_eq!(marks.order, [4, 8]);
    assert_eq!(skipped.len(), 7);
    assert!(skipped[&3].contains("Carbon"));
    assert!(skipped[&7].contains("old"));
    catalog.toggle(&mut marks, 3).unwrap();
    assert!(marks.order.contains(&2));
    assert!(catalog.toggle(&mut marks, 1).is_err());
    assert!(catalog.toggle(&mut marks, 5).is_err());
    assert_eq!(list.mods[0].status(&library), Status::Installed);
    list.mods[0].version = "1.1.0".into();
    assert_eq!(list.mods[0].status(&library), Status::Update);
    assert!(Status::Installed.accepts(Status::Update));
    assert!(!Status::New.accepts(Status::Update));
}

#[test]
fn missing_incompatible_or_cyclic_needs_leave_no_partial_marks() {
    let mut list = list(&["a", "b", "c", "d", "ok"]);
    list.mods[0].dependencies.insert("b".into(), "*".into());
    list.mods[1].dependencies.insert("a".into(), "*".into());
    list.mods[2].dependencies.insert("absent".into(), "*".into());
    list.mods[3].dependencies.insert("ok".into(), "^2".into());
    let library = crate::library::Library::default();
    let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
    let mut marks = catalog.resolve(vec![4]).unwrap();
    assert_eq!(catalog.select_all(&mut marks, &[0, 1, 2, 3]).len(), 4);
    assert_eq!(marks.order, [4]);
}

#[test]
fn installed_needs_are_reused_and_a_reviewed_update_runs_first() {
    let place = Place::new("source-need");
    write_mod(&place.mods().join("base"), "base", "");
    let library = place.read();
    let mut list = list(&["paint", "base"]);
    list.mods[0].dependencies.insert("base".into(), "^1".into());
    list.mods[1].version = "1.1.0".into();
    let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
    assert_eq!(catalog.resolve(vec![0]).unwrap().order, [0]);
    let marks = catalog.resolve(vec![0, 1]).unwrap();
    assert_eq!(marks.order, [1, 0]);
    let requests = catalog.requests(&marks, &place.mods(), &place.config());
    assert_eq!(requests[0].previous, Some(("1.0.0".into(), None)));
    list.mods[1].version = "2.0.0".into();
    let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
    assert!(catalog.resolve(vec![0, 1]).is_err());
}

fn local_batch(place: &Place) -> (Batch, net::Folder) {
    let mut list = list(&["base", "paint", "road"]);
    list.mods[1].dependencies.insert("base".into(), "*".into());
    for e in &mut list.mods {
        let file = format!("{}.zip", e.id);
        let bytes = zip(&e.id, "", "pack/files/test.txt", b"data");
        e.size = bytes.len() as u64;
        e.sha256 = format!("{:x}", Sha256::digest(&bytes));
        std::fs::write(place.0.join(&file), bytes).unwrap();
        e.package = Some(file);
    }
    let library = place.read();
    let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
    let marks = catalog.resolve(vec![0, 1, 2]).unwrap();
    (Batch::new(catalog.requests(&marks, &place.mods(), &place.config())), net::Folder(place.0.clone()))
}

#[test]
fn a_bad_download_only_stops_its_dependents() {
    let place = Place::new("source-partial");
    let (batch, source) = local_batch(&place);
    std::fs::write(place.0.join("base.zip"), b"bad").unwrap();
    let result = batch.run_with(&Progress::default(), |r, p| r.run(&source, p));
    assert_eq!(result.failed.len(), 2);
    assert!(result.failed["paint"].contains("base"));
    assert!(result.installed.contains("road"));
    assert_eq!(result.remaining, 0);
    assert_eq!(place.read().items.len(), 1);
}

#[test]
fn cancelling_keeps_finished_mods_and_never_starts_the_next() {
    let place = Place::new("source-cancel-set");
    let (batch, source) = local_batch(&place);
    let result = batch.run_with(&Progress::default(), |r, p| {
        let installed = r.run(&source, p)?;
        p.stop();
        Ok(installed)
    });
    assert!(result.installed.contains("base"));
    assert_eq!(result.remaining, 2);
    assert!(result.failed.is_empty());
    assert_eq!(place.read().items.len(), 1);
    assert!(!place.0.join(format!("mods.arriving-{}", std::process::id())).exists());
}

#[test]
fn cancellation_at_extraction_removes_the_arriving_folder() {
    let place = Place::new("source-cancel-extract");
    let (batch, source) = local_batch(&place);
    let result = batch.run_with(&Progress::default(), |r, p| {
        if r.entry.id == "base" {
            return r.run(&source, p);
        }
        let path = place.0.join(format!("{}.zip", r.entry.id));
        let found = crate::mod_files::look(&path)?.remove(0);
        // The first file is created in the staging folder before the copy loop observes Cancel.
        p.stop();
        let err = crate::mod_files::add_reviewed(&found, &r.root, p, Some(r)).unwrap_err();
        assert_eq!(err.root_cause().to_string(), "stopped");
        Err(err)
    });
    assert!(result.installed.contains("base"));
    assert_eq!(result.remaining, 2);
    assert!(!place.0.join(format!("mods.arriving-{}", std::process::id())).exists());
    assert_eq!(place.read().items.len(), 1);
}

#[test]
fn setup_only_offers_games_that_are_found_and_ticked_and_prunes_their_dependents() {
    use crate::choices::SetupGames;
    use nfsmw_config::modding::other_games::{KNOWN, Place as Game, Source};

    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("launcher.toml");
    let mut list = list(&["independent", "carbon", "needs-carbon", "city", "fairhaven"]);
    list.mods[1].installs.insert("nfsc".into(), json!({}));
    list.mods[2].dependencies.insert("carbon".into(), "^1".into());
    list.mods[3].requires.insert("features".into(), json!(["palmont"]));
    list.mods[4].installs.insert("nfsmw2012".into(), json!({}));
    let places = KNOWN
        .iter()
        .map(|game| Game { game, dir: dir.path().to_owned(), source: Source::Given, missing: None })
        .collect::<Vec<_>>();
    let library = crate::library::Library::default();
    let mut games = SetupGames::default();
    let catalog = Catalog { list: &list, library: &library, places: &places, setup: Some(&games) };
    let mut marks = Selection::default();
    assert!(catalog.select_all(&mut marks, &[0, 1, 2, 3, 4]).is_empty());
    assert_eq!(marks.order.len(), 5);
    games.set(&path, "nfsc", false).unwrap();
    let mut games = SetupGames::read(&crate::config::read(&path).unwrap());
    assert!(!games.selected("nfsc"));
    assert!(games.selected("nfsmw2012"));
    let catalog = Catalog { list: &list, library: &library, places: &places, setup: Some(&games) };
    marks = catalog.available_marks(&marks);
    assert_eq!(marks.order, [0, 4]);
    for n in [1, 2, 3] {
        assert_eq!(catalog.toggle(&mut marks, n).unwrap_err(), "Needs Carbon");
    }
    assert_eq!(catalog.select_all(&mut marks, &[0, 1, 2, 3, 4]).len(), 3);
    games.set(&path, "nfsc", true).unwrap();
    let catalog = Catalog { list: &list, library: &library, places: &places[..1], setup: Some(&games) };
    assert!(catalog.resolve(vec![2]).is_ok());
    assert_eq!(catalog.resolve(vec![4]).unwrap_err(), "Needs Most Wanted (2012)");
    assert_eq!(catalog.available_marks(&marks).order, [0]);
}

#[test]
fn setup_does_not_change_manual_marking_in_sources() {
    let mut list = list(&["carbon"]);
    list.mods[0].installs.insert("nfsc".into(), json!({}));
    let library = crate::library::Library::default();
    let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
    assert_eq!(catalog.resolve(vec![0]).unwrap().order, [0]);
}

#[test]
fn one_mark_installs_its_dependency_first_and_nothing_else() {
    let place = Place::new("source-single");
    let (all, folder) = local_batch(&place);
    let list = Listing { snapshot: snapshot(), mods: all.requests.into_iter().map(|r| r.entry).collect() };
    let selected = list.mods.iter().position(|e| e.id == "paint").unwrap();
    let library = place.read();
    let catalog = Catalog { list: &list, library: &library, places: &[], setup: None };
    let mut marks = Selection::default();
    catalog.toggle(&mut marks, selected).unwrap();
    assert_eq!(marks.roots, [selected]);
    let batch = Batch::new(catalog.requests(&marks, &place.mods(), &place.config()));
    let mut order = Vec::new();
    let result = batch.run_with(&Progress::default(), |r, p| {
        order.push(r.entry.id.clone());
        r.run(&folder, p)
    });
    assert_eq!(order, ["base", "paint"]);
    assert_eq!(result.installed.len(), 2);
    assert_eq!(place.read().items.len(), 2);
}
