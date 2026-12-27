use super::*;
use nfsmw_career::save::ProfileSave;
use nfsmw_career::save::layout::PROFILE_LEN;

struct Scratch(PathBuf);

impl Scratch {
    fn new(test: &str) -> Self {
        let root = std::env::temp_dir().join(format!("nfsmw-career-backups-{}-{test}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        Self(root)
    }
    fn dir(&self) -> ProfileDir {
        ProfileDir::new(&self.0)
    }
    fn numbers(&self) -> Vec<u32> {
        numbers(&self.0.join("mwo").join(BACKUP_DIR)).unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A profile file the loader accepts, a different one for each `mark`.
fn profile(mark: bool) -> Vec<u8> {
    let mut save = ProfileSave::from_profile_buffer(&vec![0u8; PROFILE_LEN]).unwrap();
    save.set_autosave_enabled(mark);
    save.to_bytes()
}

#[test]
fn a_damaged_career_can_be_put_back_from_its_newest_copy() {
    let scratch = Scratch::new("restore");
    let dir = scratch.dir();
    dir.write_with_extension("mwo", &profile(true), "garage.toml", b"red").unwrap();
    dir.back_up("mwo");
    fs::write(dir.path("mwo"), b"damaged").unwrap();
    let copy = dir.newest_backup("mwo").unwrap();
    let refused = dir.read("mwo").unwrap_err().to_string();
    assert!(refused.contains(&copy.display().to_string()), "the log names the copy: {refused}");
    // By hand: the content of the copy goes over the career's folder.
    fs::copy(copy.join("mwo"), dir.path("mwo")).unwrap();
    assert_eq!(dir.read("mwo").unwrap(), profile(true));
    assert_eq!(fs::read(copy.join(MOD_DATA_DIR).join("garage.toml")).unwrap(), b"red");
    assert_eq!(dir.aliases(), ["mwo"], "a copy is not a career of the list");
}

#[test]
fn a_player_named_backups_can_keep_and_remove_copies() {
    let scratch = Scratch::new("collision");
    let dir = scratch.dir();
    let alias = "backups";
    let bytes = profile(true);
    dir.write(alias, &bytes).unwrap();
    dir.back_up(alias);
    assert_eq!(fs::read(dir.newest_backup(alias).unwrap().join(alias)).unwrap(), bytes);
    dir.remove(alias).unwrap();
    assert!(!dir.root().join(alias).exists());
}

#[test]
fn the_last_three_different_copies_stay() {
    let scratch = Scratch::new("three");
    let dir = scratch.dir();
    dir.back_up("mwo");
    assert!(!scratch.0.exists(), "no career, nothing made");
    for turn in 0..5 {
        dir.write("mwo", &profile(turn % 2 == 0)).unwrap();
        dir.back_up("mwo");
        dir.back_up("mwo");
    }
    assert_eq!(scratch.numbers(), [3, 4, 5], "loading it twice without a change makes one copy");
}

#[test]
fn an_unfinished_copy_is_made_again_and_foreign_folders_stay() {
    let scratch = Scratch::new("unfinished");
    let dir = scratch.dir();
    dir.write("mwo", &profile(true)).unwrap();
    let backups = scratch.0.join("mwo").join(BACKUP_DIR);
    fs::create_dir_all(backups.join(UNFINISHED)).unwrap();
    fs::write(backups.join(UNFINISHED).join("left over"), b"part").unwrap();
    fs::create_dir_all(backups.join("mine")).unwrap();
    dir.back_up("mwo");
    assert_eq!(scratch.numbers(), [1]);
    assert!(!backups.join("0001").join("left over").exists() && backups.join("mine").exists());
}

#[test]
fn deleting_a_career_deletes_its_copies() {
    let scratch = Scratch::new("delete");
    let dir = scratch.dir();
    dir.write("mwo", &profile(true)).unwrap();
    dir.back_up("mwo");
    dir.remove("mwo").unwrap();
    assert!(!scratch.0.join("mwo").exists());
}
