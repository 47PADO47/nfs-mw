use std::io::{Cursor, Write};
use std::sync::atomic::{AtomicUsize, Ordering};

use zip::ZipWriter;
use zip::write::SimpleFileOptions;

use super::*;
use crate::library::tests::{Place, write_mod};

fn manifest(id: &str) -> String {
    // Tests run side by side and ask for the same id.
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let place = Place::new(&format!("manifest-{id}-{}", CALLS.fetch_add(1, Ordering::Relaxed)));
    write_mod(&place.0, id, "");
    std::fs::read_to_string(place.0.join(MANIFEST_FILE)).unwrap()
}

fn archive(place: &Place, name: &str, files: &[(&str, &str)]) -> PathBuf {
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (file, text) in files {
        zip.start_file(*file, SimpleFileOptions::default()).unwrap();
        zip.write_all(text.as_bytes()).unwrap();
    }
    let path = place.0.join(name);
    std::fs::write(&path, zip.finish().unwrap().into_inner()).unwrap();
    path
}

fn names(dir: &Path) -> Vec<String> {
    let mut all: Vec<_> =
        std::fs::read_dir(dir).unwrap().map(|entry| entry.unwrap().file_name().into_string().unwrap()).collect();
    all.sort();
    all
}

#[test]
fn a_mod_comes_out_of_an_archive_and_a_folder() {
    let place = Place::new("add");
    let zip = archive(
        &place,
        "a.zip",
        &[("pack/mod.toml", &manifest("a.mod")), ("pack/files/x.bin", "x"), ("readme.txt", "not the mod's")],
    );
    let found = look(&zip).unwrap();
    assert_eq!((found.len(), found[0].id.as_str(), found[0].has_code), (1, "a.mod", false));
    let dir = add(&found[0], &place.mods(), &Progress::default()).unwrap();
    assert_eq!(names(&dir), ["files", "mod.toml"]);
    let again = look(&dir).unwrap();
    assert!(add(&again[0], &place.mods(), &Progress::default()).is_err(), "a mod is not copied onto itself");
    write_mod(&place.0.join("loose/b"), "b.mod", "");
    let found = look(&place.0.join("loose")).unwrap();
    add(&found[0], &place.mods(), &Progress::default()).unwrap();
    assert_eq!(names(&place.mods()), ["a.mod", "b.mod"]);
}

#[test]
fn an_unsafe_archive_leaves_nothing_anywhere() {
    let place = Place::new("unsafe");
    for (at, bad) in ["../../outside.txt", "C:/outside.txt", "files/../../../outside.txt", "nul"].iter().enumerate() {
        let zip = archive(&place, &format!("{at}.zip"), &[("mod.toml", &manifest("a.mod")), (bad, "x")]);
        let found = look(&zip).unwrap();
        let error = add(&found[0], &place.mods(), &Progress::default()).unwrap_err();
        assert!(error.to_string().contains("unsafe"), "{bad}: {error:#}");
    }
    assert!(names(&place.mods()).is_empty());
    assert_eq!(names(&place.0), ["0.zip", "1.zip", "2.zip", "3.zip", "mods"]);
    let other = archive(&place, "other.zip", &[("CARS/X/GEOMETRY.BIN", "x")]);
    assert!(look(&other).unwrap_err().to_string().contains("mod.toml"));
    std::fs::write(place.0.join("x.rar"), b"Rar!").unwrap();
    assert!(look(&place.0.join("x.rar")).unwrap_err().to_string().contains("Unpack"));
}

/// Makes a folder junction, as the mods on a developer's PC are.
#[cfg(windows)]
fn junction(at: &Path, to: &Path) {
    let done = std::process::Command::new("cmd").args(["/C", "mklink", "/J"]).arg(at).arg(to).output().unwrap();
    assert!(done.status.success(), "{done:?}");
}

#[cfg(windows)]
#[test]
fn removing_a_linked_mod_leaves_what_it_leads_to() {
    let place = Place::new("junction");
    let real = place.0.join("elsewhere").join("a.mod");
    write_mod(&real, "a.mod", "");
    let at = place.mods().join("a.mod");
    junction(&at, &real);
    assert_eq!(link(&at).as_deref(), Some(real.as_path()));
    remove(&at).unwrap();
    assert!(names(&place.mods()).is_empty() && real.join(MANIFEST_FILE).is_file());
    // Also when a new version takes its place.
    junction(&at, &real);
    let zip = archive(&place, "a.zip", &[("mod.toml", &manifest("a.mod")), ("new.txt", "new")]);
    add(&look(&zip).unwrap()[0], &place.mods(), &Progress::default()).unwrap();
    assert!(link(&at).is_none() && at.join("new.txt").is_file());
    assert_eq!(names(&real), [MANIFEST_FILE]);
}

#[test]
fn a_folder_that_is_no_mod_is_never_removed() {
    let place = Place::new("no-mod");
    std::fs::write(place.mods().join("mine.txt"), b"x").unwrap();
    assert!(remove(&place.mods()).is_err());
    assert!(place.mods().join("mine.txt").is_file());
}

/// Puts a folder in the real recycle bin, so it runs only when asked for.
#[cfg(windows)]
#[test]
#[ignore = "leaves a small folder in the recycle bin"]
fn a_real_folder_goes_to_the_recycle_bin() {
    let place = Place::new("recycle");
    let dir = place.mods().join("a.mod");
    write_mod(&dir, "a.mod", "");
    remove(&std::fs::canonicalize(&dir).unwrap()).unwrap();
    assert!(names(&place.mods()).is_empty());
}
