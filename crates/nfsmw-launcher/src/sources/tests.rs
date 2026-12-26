//! All source tests run offline. The transport serves local data, including the error cases.
use super::*;
use crate::library::tests::{Place, write_mod};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use zip::{ZipWriter, write::SimpleFileOptions};

struct Fake(Vec<u8>);
impl net::Fetch for Fake {
    fn open(&self, url: &str, _release: bool) -> Result<Box<dyn Read>> {
        ensure!(url.starts_with("https://"), "offline");
        Ok(Box::new(Cursor::new(self.0.clone())))
    }
}

fn repo() -> Repo {
    Repo::parse("https://github.com/Test/Content.git/").unwrap()
}

fn snapshot() -> Snapshot {
    Snapshot { repo: repo(), commit: "a".repeat(40) }
}

fn zip(id: &str, tail: &str, file: &str, data: &[u8]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    writer.start_file("pack/mod.toml", SimpleFileOptions::default()).unwrap();
    write!(writer,"[mod]\nid='{id}'\nname='Pack'\nversion='1.0.0'\n[api]\nblackbox_modding='0.1'\n[games]\nsupported=['nfsmw']\n{tail}").unwrap();
    writer.start_file(file, SimpleFileOptions::default()).unwrap();
    writer.write_all(data).unwrap();
    writer.finish().unwrap().into_inner()
}

fn package() -> Vec<u8> {
    zip("pack", "", "pack/files/new.txt", b"data")
}

fn request(root: PathBuf, bytes: &[u8]) -> Install {
    let entry=serde_json::from_value(json!({
        "name":"Pack","version":"1.0.0","id":"pack","authors":["Team"],"category":"world","license":"CC0",
        "description":"Trees","package":"packages/pack.zip","size":bytes.len(),"sha256":format!("{:x}",Sha256::digest(bytes))
    })).unwrap();
    Install { snapshot: snapshot(), entry, root, alternative: None, previous: None }
}

#[test]
fn repository_links_cannot_change_host_or_scheme() {
    assert_eq!(repo().slug, "test/content");
    for link in [
        "http://github.com/a/b",
        "https://github.com@outside.example/a/b",
        "https://github.com/a/../x",
        "https://github.com/a/%2e",
        "https://github.com/a/b?token=1",
        "https://github.com/a/.",
        "file:///dir",
        "https://github.com/a/b#x",
    ] {
        assert!(Repo::parse(link).is_err(), "{link}");
    }
    for path in ["../bad.zip", "https://example.com/a.zip", "/bad.zip", "a//b", "a%2fb", "a\\b", "aux.foo"] {
        assert!(!relative(path));
    }
}

#[test]
fn verified_install_is_bound_to_source_and_version() {
    let place = Place::new("source-restore");
    let bytes = package();
    let mut req = request(place.mods(), &bytes);
    let source = Fake(bytes);
    let p = Progress::default();
    let target = place.mods().join("pack");
    write_mod(&target, "pack", "");
    std::fs::write(target.join("old.txt"), "old").unwrap();
    assert!(req.run(&source, &p).is_err(), "no replacement without review");
    req.previous = Some(("1.0.0".into(), None));
    req.run(&source, &p).unwrap();
    assert_eq!(origin(&target).as_deref(), Some("test/content"));
    assert!(crate::versions::previous(&target, "pack").unwrap().join("old.txt").is_file());
    req.snapshot.repo = Repo::parse("https://github.com/other/repo").unwrap();
    assert!(req.run(&source, &p).is_err(), "stale consent does not authorize another origin");
}

#[test]
fn wrong_hash_oversize_truncation_and_cancel_never_publish() {
    let place = Place::new("source-download");
    let mut bytes = package();
    let mut req = request(place.mods(), &bytes);
    let progress = Progress::default();
    bytes[0] ^= 1;
    assert!(req.run(&Fake(bytes.clone()), &progress).unwrap_err().to_string().contains("SHA-256"));
    assert!(req.run(&Fake(bytes[1..].to_vec()), &progress).unwrap_err().to_string().contains("cut short"));
    bytes.push(0);
    assert!(req.run(&Fake(bytes), &progress).unwrap_err().to_string().contains("size"));
    progress.stop();
    assert!(req.run(&Fake(package()), &progress).unwrap_err().to_string().contains("Cancelled"));
    req.entry.size = MAX_ZIP + 1;
    assert!(req.entry.check().is_err());
    assert_eq!(std::fs::read_dir(place.mods()).unwrap().count(), 0);
}

#[test]
fn only_one_matching_content_mod_may_be_installed() {
    let place = Place::new("source-unpack");
    for bytes in [
        zip("pack", "", "pack/../../escape", b"bad"),
        zip("wrong", "", "pack/data", b"ok"),
        zip("pack", "", "pack/files/nested/.hidden.DlL", b"bad"),
        zip("pack", "", "pack/bin.so.1", b"bad"),
        zip("pack", "", "pack/program.exe", b"bad"),
        zip("pack", "", "pack/image.png", b"MZbinary"),
        zip("pack", "[library]\n", "pack/content", b"ok"),
        zip("pack", "", "pack/files/mod.toml", b"bad"),
        zip("pack", "", "other/file", b"bad"),
        zip("pack", "", "pack/.nfsmw-source", b"forged"),
    ] {
        let req = request(place.mods(), &bytes);
        assert!(req.run(&Fake(bytes), &Progress::default()).is_err());
        assert_eq!(std::fs::read_dir(place.mods()).unwrap().count(), 0);
    }
    assert!(!place.0.join("escape").exists());
}

#[test]
fn offline_and_malformed_replies_do_not_install() {
    struct Offline;
    impl net::Fetch for Offline {
        fn open(&self, _url: &str, _release: bool) -> Result<Box<dyn Read>> {
            anyhow::bail!("offline")
        }
    }
    assert!(fetch(repo(), &Offline, &Progress::default()).unwrap_err().to_string().contains("offline"));
    assert!(parse(snapshot(), br#"{"format":2,"mods":[]}"#).is_err());
    assert!(net::bytes(&Fake(vec![0; 10]), "https://github.com/", 4, &Progress::default()).is_err());
}

/// A local copy of a publisher's output can be exercised without putting any of its contents into the repository.
#[test]
fn local_repository_round_trip() {
    let scratch = tempfile::tempdir().unwrap();
    let data = package();
    let entry = json!({"name":"Pack","version":"1.0.0","id":"pack","authors":["Team"],"category":"world",
        "license":"CC0","description":"Trees","package":"pack.zip","size":data.len(),"sha256":format!("{:x}",Sha256::digest(&data))});
    std::fs::write(scratch.path().join("pack.zip"), data).unwrap();
    std::fs::write(scratch.path().join("mods.json"), json!({"format":1,"mods":[entry]}).to_string()).unwrap();
    run_example(scratch.path());
    if let Some(folder) = std::env::var_os("NFSMW_SOURCE_EXAMPLE") {
        run_example(Path::new(&folder));
    }
}

fn run_example(folder: &Path) {
    struct Local<'a>(&'a Path);
    impl net::Fetch for Local<'_> {
        fn open(&self, url: &str, _release: bool) -> Result<Box<dyn Read>> {
            if url.starts_with("https://api.github.com/") {
                let data = json!([{"sha":"a".repeat(40)}]).to_string();
                return Ok(Box::new(Cursor::new(data.into_bytes())));
            }
            let prefix = snapshot().raw("");
            let path = url.strip_prefix(&prefix).context("not pinned")?;
            ensure!(relative(path), "unsafe request");
            Ok(Box::new(std::fs::File::open(self.0.join(path))?))
        }
    }
    let place = Place::new("publisher");
    let source = Local(folder);
    let listing = fetch(repo(), &source, &Progress::default()).unwrap();
    let n = listing.mods.len();
    assert!(n > 0);
    for entry in listing.mods {
        let req = Install {
            snapshot: listing.snapshot.clone(),
            entry,
            root: place.mods(),
            alternative: None,
            previous: None,
        };
        let path = req.run(&source, &Progress::default()).unwrap();
        assert_eq!(origin(&path).as_deref(), Some("test/content"));
    }
    assert_eq!(place.read().items.len(), n);
}

#[test]
fn same_repository_release_and_version_checks() {
    struct Asset(Vec<u8>);
    impl net::Fetch for Asset {
        fn open(&self, url: &str, release: bool) -> Result<Box<dyn Read>> {
            assert!(release);
            assert_eq!(url, "https://github.com/test/content/releases/download/v1/pack.zip");
            Ok(Box::new(Cursor::new(self.0.clone())))
        }
    }
    let place = Place::new("source-release");
    let bytes = package();
    let mut req = request(place.mods(), &bytes);
    req.entry.package = None;
    req.entry.release = Some(Release { tag: "v1".into(), asset: "pack.zip".into() });
    let source = Asset(bytes);
    req.entry.version = "1.10.0".into();
    assert!(req.entry.comparison("1.9.9").unwrap().is_gt());
    assert!(req.run(&source, &Progress::default()).unwrap_err().to_string().contains("version differs"));
    req.entry.version = "1.0.0".into();
    req.entry.conflicts.insert("previous".into(), ">=1.2".into());
    assert!(req.entry.conflicts_with("previous", "1.2.0"));
    assert!(!req.entry.conflicts_with("previous", "1.1.9"));
    req.run(&source, &Progress::default()).unwrap();
    req.entry.release = Some(Release { tag: "../outside".into(), asset: "x.zip".into() });
    assert!(req.entry.check().is_err());
}

#[test]
fn replacing_a_differently_named_folder_keeps_the_old_files_and_switches_once() {
    for mode in ["all", "allowlist"] {
        let place = Place::new(&format!("source-alternative-{mode}"));
        let old = place.mods().join("old");
        write_mod(&old, "old", "");
        let path = old.join("mod.toml");
        let text = std::fs::read_to_string(&path).unwrap().replace("The old", "Pack");
        std::fs::write(&path, &text).unwrap();
        let config = format!("[mods]\nmode='{mode}'\nallowlist=['old']\n[mods.old]\nmine=42");
        std::fs::write(place.config(), &config).unwrap();
        let current = place.read();
        let bytes = zip("pack", "[conflicts]\nold='*'\n", "pack/files/data", b"data");
        let mut req = request(place.mods(), &bytes);
        assert!(req.entry.alternative(&current).is_none(), "a title alone cannot replace another mod");
        req.entry.conflicts.insert("old".into(), "*".into());
        let old_copy = req.entry.alternative(&current).unwrap();
        req.alternative = Some(Alternative::new(place.config(), old_copy));
        let p = Progress::default();
        let mut wrong = request(place.mods(), &package());
        wrong.alternative = req.alternative.clone();
        assert!(wrong.run(&Fake(package()), &p).is_err(), "the ZIP itself must declare the conflict");
        assert!(!place.mods().join("pack").exists());
        let source = Fake(bytes);
        std::fs::write(place.config(), "broken = [").unwrap();
        assert!(req.run(&source, &p).is_err(), "a failed switch undoes publication");
        assert!(!place.mods().join("pack").exists());
        assert_eq!(std::fs::read_to_string(&path).unwrap(), text);
        std::fs::write(place.config(), config).unwrap();
        req.run(&source, &p).unwrap();
        assert_eq!(std::fs::read_to_string(path).unwrap(), text);
        let library = place.read();
        assert_eq!(library.items.len(), 2);
        for item in library.items {
            assert_eq!(item.row.enabled, item.row.id == "pack");
        }
        assert_eq!(crate::config::read(&place.config()).unwrap()["mods"]["old"]["mine"].as_integer(), Some(42));
    }
}
