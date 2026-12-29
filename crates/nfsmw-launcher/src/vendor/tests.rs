use super::*;
use std::collections::BTreeSet;

#[test]
fn pins_only_include_the_expected_release_dlls_and_terms() {
    for (kit, dlls, notices) in [(Kit::Nvidia, 11, 3), (Kit::DirectX, 2, 3)] {
        let pack = kit.pack();
        assert!(pack.url.starts_with("https://github.com/") && pack.url.contains("/releases/download/"));
        assert!(pack.size <= 512 * 1024 * 1024);
        assert!(crate::updater::package::hex(&pack.sha256, 64));
        let mut names = BTreeSet::new();
        let mut end = 0;
        for entry in &pack.files {
            assert!(names.insert(entry.name.to_lowercase()));
            assert!(!entry.name.contains(['/', '\\', ':']));
            assert!(entry.path.starts_with("bin/x64/") || entry.path.ends_with(".txt"));
            assert!(!entry.path.contains("development"));
            assert!(entry.offset >= end && entry.size > 0 && entry.compressed > 0);
            end = entry.offset + entry.compressed;
            assert!(end <= pack.size);
            assert!(crate::updater::package::hex(&entry.sha256, 64));
        }
        assert_eq!(names.iter().filter(|n| n.ends_with(".dll")).count(), dlls);
        assert_eq!(names.len(), dlls + notices);
    }
}

#[test]
fn rtx_requires_the_right_vendor_and_product() {
    assert!(is_rtx(0x10de, "NVIDIA GeForce RTX 5070 Ti"));
    assert!(is_rtx(0x10de, "NVIDIA RTX A4000"));
    assert!(!is_rtx(0x10de, "NVIDIA GeForce GTX 1080"));
    assert!(!is_rtx(0x1002, "RTX"));
}

#[test]
fn the_card_with_the_most_memory_counts_unless_there_is_an_rtx_card() {
    let card = |vendor, name: &str, gib: usize| (vendor, name.to_owned(), gib << 30);
    let inside = card(0x1002, "AMD Radeon(TM) Graphics", 0);
    assert_eq!(kind(&[]), Adapter::Unknown);
    assert_eq!(kind(&[inside.clone(), card(0x1002, "AMD Radeon RX 9070 XT", 16)]), Adapter::Radeon);
    assert_eq!(kind(&[inside.clone(), card(0x10de, "NVIDIA GeForce GTX 1080", 8)]), Adapter::Other);
    assert_eq!(
        kind(&[card(0x1002, "AMD Radeon RX 7900", 20), card(0x10de, "NVIDIA GeForce RTX 4060", 8)]),
        Adapter::Rtx
    );
    assert_eq!(kind(&[inside]), Adapter::Radeon);
}

#[cfg(windows)]
#[test]
fn setup_only_prompts_rtx_and_never_prompts_a_supplied_build() {
    use Adapter::*;
    use State::*;
    assert!(Kit::Nvidia.offered(Missing, Rtx, true));
    assert!(!Kit::Nvidia.offered(Missing, Unknown, true));
    assert!(Kit::Nvidia.offered(Missing, Unknown, false));
    assert!(!Kit::DirectX.offered(Missing, Rtx, true));
    for setup in [true, false] {
        assert!(!Kit::Nvidia.offered(Missing, Other, setup));
        assert!(!Kit::Nvidia.offered(Missing, Radeon, setup));
        assert!(!Kit::Nvidia.offered(Supplied, Rtx, setup));
        assert!(!Kit::DirectX.offered(Supplied, Rtx, setup));
    }
}

#[test]
fn damaged_or_old_sets_are_never_passed_to_the_game_and_foreign_files_survive() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    let kit = Kit::Nvidia;
    let old = root.join(ROOT).join("streamline-1.0");
    fs::create_dir_all(&old).unwrap();
    assert_eq!(kit.state(root), State::Missing);
    let managed = kit.directory(root);
    fs::create_dir(&managed).unwrap();
    fs::write(managed.join(OWNER), &kit.pack().sha256).unwrap();
    fs::write(managed.join("sl.common.dll"), b"wrong").unwrap();
    assert_eq!(kit.state(root), State::Damaged);
    let mut cmd = Command::new("game");
    configure(&mut cmd, root);
    assert_eq!(cmd.get_envs().count(), 0);
    fs::write(managed.join("keep.txt"), "untouched").unwrap();
    assert!(kit.remove(root).is_err());
    assert_eq!(fs::read_to_string(managed.join("keep.txt")).unwrap(), "untouched");
    fs::remove_file(managed.join("keep.txt")).unwrap();
    kit.remove(root).unwrap();
    assert!(old.is_dir() && !managed.exists());
    for file in kit.pack().files.iter().filter(|e| e.name.ends_with(".dll")) {
        fs::write(root.join(&file.name), b"bundled").unwrap();
    }
    assert_eq!(kit.state(root), State::Supplied);
    assert!(kit.remove(root).is_err());
}

#[cfg(windows)]
#[test]
#[ignore = "explicit vendor download check, uses a disposable installation"]
fn official_download_uses_verified_files_and_is_removable() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path();
    for kit in [Kit::Nvidia, Kit::DirectX] {
        let progress = Progress::default();
        let text = kit.terms(&progress).unwrap();
        assert!(text.contains(kit.vendor()));
        let p = Progress::default();
        kit.install(root, &p).unwrap();
        println!("{} checked, progress phase {}", kit.label(), p.phase());
        assert_eq!(kit.state(root), State::Installed);
        let mut cmd = Command::new("game");
        configure(&mut cmd, root);
        assert!(cmd.get_envs().any(|(k, _)| k == "PATH"));
        if kit == Kit::Nvidia {
            assert!(cmd.get_envs().any(|(k, _)| k == "STREAMLINE_PLUGIN_DIR"));
        }
        kit.remove(root).unwrap();
        assert_eq!(kit.state(root), State::Missing);
    }
}
