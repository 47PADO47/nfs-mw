use super::*;

struct Scratch(std::path::PathBuf);
impl Scratch {
    fn new() -> Self {
        Self(std::env::temp_dir().join(format!(
            "paired-save-{}-{}",
            std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()
        )))
    }
}
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn stage(profiles: &ProfileDir, old: &[u8], next: &[u8]) {
    let folder = profiles.mod_data_dir("PLAYER").unwrap();
    // Write the original on-disk layout independently of the current serializer.
    let pending = serde_json::json!({
        "version": 1, "extension": "garage.toml",
        "before_native": fingerprint(old), "after_native": fingerprint(next),
        "before": b"old RGB", "after": b"new RGB",
    });
    replace(&folder.join(JOURNAL), &serde_json::to_vec(&pending).unwrap()).unwrap();
    replace(&folder.join("garage.toml"), b"new RGB").unwrap();
}

#[test]
#[cfg(windows)]
fn a_locked_profile_rolls_back_the_already_replaced_win() {
    use nfsmw_career::save::{ProfileSave, layout::PROFILE_LEN};
    use std::os::windows::fs::OpenOptionsExt;
    let scratch = Scratch::new();
    let profiles = ProfileDir::new(&scratch.0);
    let mut profile = ProfileSave::from_profile_buffer(&vec![0; PROFILE_LEN]).unwrap();
    let old = profile.to_bytes();
    profile.set_autosave_enabled(true);
    let next = profile.to_bytes();
    let alias = "PLAYER";
    let path = profiles.mod_data_dir(alias).unwrap().join("palmont.toml");
    let before = b"version = 1\nwins = 0";
    let after = b"version = 1\nwins = 1";
    profiles.write_with_extension(alias, &old, "palmont.toml", before).unwrap();
    // Allow reads for staging, but deny the final profile rename.
    let lock = fs::OpenOptions::new().read(true).share_mode(1).open(profiles.path(alias)).unwrap();
    let result = profiles.write_bundle(alias, &next, None, Some(("palmont.toml", after)));
    drop(lock);
    assert!(result.is_err());
    assert_eq!(profiles.read(alias).unwrap(), old);
    assert_eq!(fs::read(path).unwrap(), before);
}

#[test]
fn reload_after_a_palmont_interruption_follows_the_profile_commit() {
    use nfsmw_career::save::{ProfileSave, layout::PROFILE_LEN};

    let scratch = Scratch::new();
    let profiles = ProfileDir::new(&scratch.0);
    let mut profile = ProfileSave::from_profile_buffer(&vec![0; PROFILE_LEN]).unwrap();
    let old = profile.to_bytes();
    let mut settings = profile.settings().unwrap();
    settings.cash = 500;
    profile.set_settings(&settings).unwrap();
    let paid = profile.to_bytes();
    let folder = profiles.mod_data_dir("PLAYER").unwrap();
    let progress = folder.join("palmont.toml");
    let garage = folder.join("garage.toml");
    let win = b"version = 1\nwins = 1\n[races.street]\nwins = 1\npaid = true\n";
    profiles.write_with_extension("PLAYER", &old, "garage.toml", b"old").unwrap();
    let pending = Pending {
        version: 2,
        before_native: Some(fingerprint(&old)),
        after_native: fingerprint(&paid),
        first: Extension::stage(&folder, ("garage.toml", b"new")).unwrap(),
        second: Some(Extension::stage(&folder, ("palmont.toml", win)).unwrap()),
    };
    let journal = folder.join(JOURNAL);
    for committed in [false, true] {
        replace(&journal, &serde_json::to_vec(&pending).unwrap()).unwrap();
        pending.apply(&folder, true).unwrap();
        if committed {
            profiles.replace_profile("PLAYER", &paid).unwrap();
            fs::remove_file(&progress).unwrap();
        }
        let loaded = profiles.read("PLAYER").unwrap();
        assert!(!journal.exists());
        if committed {
            assert_eq!(loaded, paid);
            assert_eq!(fs::read(&garage).unwrap(), b"new");
            assert_eq!(fs::read(&progress).unwrap(), win);
            continue;
        }
        assert_eq!(loaded, old);
        assert_eq!(fs::read(&garage).unwrap(), b"old");
        assert!(!progress.exists());
    }
}

#[test]
fn interrupted_rgb_purchase_restores_old_extension_before_any_other_save() {
    let scratch = Scratch::new();
    let profiles = ProfileDir::new(&scratch.0);
    profiles.write("PLAYER", b"same parts; cash 100").unwrap();
    stage(&profiles, b"same parts; cash 100", b"same parts; cash 80");
    profiles.write("PLAYER", b"unrelated autosave").unwrap();
    assert_eq!(fs::read(profiles.mod_data_dir("PLAYER").unwrap().join("garage.toml")).unwrap(), b"old RGB");
    assert_eq!(fs::read(profiles.path("PLAYER")).unwrap(), b"unrelated autosave");
}

#[test]
fn committed_rgb_purchase_recovers_new_extension_before_profile_read() {
    let scratch = Scratch::new();
    let profiles = ProfileDir::new(&scratch.0);
    profiles.write("PLAYER", b"cash 100").unwrap();
    stage(&profiles, b"cash 100", b"cash 80");
    profiles.replace_profile("PLAYER", b"cash 80").unwrap();
    let file = profiles.mod_data_dir("PLAYER").unwrap().join("garage.toml");
    fs::remove_file(&file).unwrap();
    // The fake native bytes fail load validation, but recovery must happen before validation.
    assert!(profiles.read("PLAYER").is_err());
    assert_eq!(fs::read(&file).unwrap(), b"new RGB");
    assert!(!file.parent().unwrap().join(JOURNAL).exists());
}

#[test]
fn failed_recovery_blocks_native_overwrite_and_can_retry() {
    let scratch = Scratch::new();
    let profiles = ProfileDir::new(&scratch.0);
    profiles.write("PLAYER", b"cash 100").unwrap();
    stage(&profiles, b"cash 100", b"cash 80");
    let file = profiles.mod_data_dir("PLAYER").unwrap().join("garage.toml");
    fs::remove_file(&file).unwrap();
    fs::create_dir(&file).unwrap();
    assert!(profiles.write("PLAYER", b"unrelated autosave").is_err());
    assert_eq!(fs::read(profiles.path("PLAYER")).unwrap(), b"cash 100");
    assert!(file.parent().unwrap().join(JOURNAL).is_file());
    fs::remove_dir(&file).unwrap();
    recover(&profiles, "PLAYER").unwrap();
    assert_eq!(fs::read(&file).unwrap(), b"old RGB");
}

#[test]
fn paired_write_publishes_both_and_rejects_escaping_paths() {
    let scratch = Scratch::new();
    let profiles = ProfileDir::new(&scratch.0);
    profiles.write_with_extension("PLAYER", b"cash 80", "garage.toml", b"new RGB").unwrap();
    assert_eq!(fs::read(profiles.path("PLAYER")).unwrap(), b"cash 80");
    assert_eq!(fs::read(profiles.mod_data_dir("PLAYER").unwrap().join("garage.toml")).unwrap(), b"new RGB");
    for name in ["../garage.toml", "..\\garage.toml", "C:garage.toml", JOURNAL] {
        assert!(profiles.write_with_extension("PLAYER", b"bad", name, b"bad").is_err());
    }
}
