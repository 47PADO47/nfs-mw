use super::*;

#[test]
fn only_stable_newer_official_packages_are_offered() {
    let mut release = serde_json::json!({"draft":false,"prerelease":false,"tag_name":"v1.1.0","assets":[{"state":"uploaded","size":8,"name":ZIP,"digest":format!("sha256:{}","1".repeat(64))}]});
    assert!(offer("1.0.0", &release).unwrap().is_some());
    assert!(offer("1.1.0", &release).unwrap().is_none());
    assert!(offer("2.0.0", &release).unwrap().is_none());
    release["draft"] = true.into();
    assert!(offer("1.0.0", &release).unwrap().is_none());
    release["draft"] = false.into();
    release["assets"][0]["digest"] = "".into();
    assert!(offer("1.0.0", &release).is_err());
}
use super::package::{FILES, GAME, LAUNCHER, MANIFEST, Manifest};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::io::{Cursor, Write};
use zip::{ZipWriter, write::SimpleFileOptions};

fn checksum(data: &[u8]) -> String {
    format!("{:x}", Sha256::digest(data))
}

pub(super) fn write_release(root: &Path, version: &str) {
    fs::create_dir_all(root).unwrap();
    let files = FILES.map(|name| {
        let data = format!("{name} of {version}");
        fs::write(root.join(name), &data).unwrap();
        json!({"name":name,"size":data.len(),"sha256":checksum(data.as_bytes())})
    });
    let manifest = json!({"version":version,"revision":"a".repeat(40),"files":files});
    fs::write(root.join(MANIFEST), manifest.to_string()).unwrap();
}

fn zip_bytes(override_file: Option<(&str, &str)>) -> Vec<u8> {
    let dir = tempfile::tempdir().unwrap();
    write_release(dir.path(), "1.1.0");
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for name in FILES.into_iter().chain([MANIFEST]) {
        let mut data = fs::read(dir.path().join(name)).unwrap();
        let mut output = name;
        if name == GAME
            && let Some((replacement, content)) = override_file
        {
            output = replacement;
            data = content.as_bytes().to_vec();
        }
        zip.start_file(output, SimpleFileOptions::default()).unwrap();
        zip.write_all(&data).unwrap();
    }
    zip.finish().unwrap().into_inner()
}

fn release(bytes: &[u8]) -> Release {
    Release { version: "1.1.0".into(), size: bytes.len() as u64, sha256: checksum(bytes) }
}

#[test]
fn a_new_player_follows_the_main_branch_without_build_overrides() {
    use crate::{
        choices::Own,
        updates::{Build, Source},
    };
    let dir = tempfile::tempdir().unwrap();
    write_release(dir.path(), "1.0.0");
    let build = Build::read(dir.path());
    assert_eq!(build.label(), "Version 1.0.0");
    assert_eq!(build.revision.as_deref(), Some("a".repeat(40).as_str()));
    let own = Own::read(&toml::Table::new(), &build);
    assert!(own.mods_dir.is_none() && build.profile_dir.is_none());
    assert_eq!(Source::of(&own, &build), Source { repository: "47PADO47/nfs-mw".into(), follow: "main".into() });
}

#[test]
fn old_profile_and_local_build_settings_cannot_redirect_a_packaged_copy() {
    use crate::{
        choices::Own,
        updates::{Build, Source},
    };
    let dir = tempfile::tempdir().unwrap();
    write_release(dir.path(), "1.0.0");
    fs::write(
        dir.path().join("BUILD.json"),
        r#"{"revision":"deadbeef","update":{"repository":"other/repo","follow":"test"}}"#,
    )
    .unwrap();
    let build = Build::read(dir.path());
    let saved = "update_repository='some/fork'\nupdate_follow='dev'".parse().unwrap();
    let own = Own::read(&saved, &build);
    assert_eq!(Source::of(&own, &build), Source { repository: "47PADO47/nfs-mw".into(), follow: "main".into() });
    assert_eq!(build.revision, Some("a".repeat(40)));
    assert_eq!(own.repository.as_deref(), Some("some/fork"));
}

#[test]
fn loopback_download_checks_the_whole_package_without_replacing_any_files() {
    use std::net::TcpListener;
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_release(root, "1.0.0");
    let bytes = zip_bytes(None);
    let offer = release(&bytes);
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/package", listener.local_addr().unwrap());
    let server = std::thread::spawn(move || {
        let (mut client, _) = listener.accept().unwrap();
        let mut request = [0; 1024];
        let count = client.read(&mut request).unwrap();
        assert!(request[..count].starts_with(b"GET /package"));
        write!(client, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", bytes.len()).unwrap();
        client.write_all(&bytes).unwrap();
    });
    let mut response = ureq::get(&url).call().unwrap();
    let stage = transaction::stage(root).unwrap();
    let target = stage.path().join("new");
    let prepared = offer.receive(root, response.body_mut().as_reader(), stage, &Progress::default()).unwrap();
    server.join().unwrap();
    let incoming = Manifest::read(&target).unwrap();
    assert_eq!(incoming.version, "1.1.0");
    incoming.verify(&target).unwrap();
    assert_eq!(Manifest::read(root).unwrap().version, "1.0.0");
    drop(prepared);
    assert!(!target.exists());
}

#[test]
fn rejects_bad_hashes_sizes_paths_duplicates_versions_and_cancellation_before_any_swap() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_release(root, "1.0.0");
    let original = Manifest::read(root).unwrap();
    let bytes = zip_bytes(None);
    let reject = |offer: Release, body: &[u8], p: &Progress| {
        assert!(offer.receive(root, body, transaction::stage(root).unwrap(), p).is_err());
        original.verify(root).unwrap();
    };
    let p = Progress::default();
    reject(release(&bytes), &bytes[..bytes.len() - 1], &p);
    reject(Release { size: 1, ..release(&bytes) }, &bytes, &p);
    reject(Release { sha256: "0".repeat(64), ..release(&bytes) }, &bytes, &p);
    reject(Release { version: "1.2.0".into(), ..release(&bytes) }, &bytes, &p);
    for name in [GAME, "../release.json", "mods/mod.toml", "C:/outside"] {
        let data = zip_bytes(Some((name, "not the expected file")));
        reject(release(&data), &data, &p);
    }
    // The writer refuses duplicate names. Rename the second header in the finished byte stream.
    let mut duplicate = zip_bytes(Some(("xxxxx-launcher.exe", "extra")));
    for i in 0..=duplicate.len() - LAUNCHER.len() {
        if &duplicate[i..i + LAUNCHER.len()] == b"xxxxx-launcher.exe" {
            duplicate[i..i + LAUNCHER.len()].copy_from_slice(LAUNCHER.as_bytes());
        }
    }
    reject(release(&duplicate), &duplicate, &p);
    p.stop();
    reject(release(&bytes), &bytes, &p);
}
