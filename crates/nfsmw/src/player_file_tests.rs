use super::*;
use std::collections::BTreeSet;

#[derive(Debug, PartialEq)]
struct Lines(BTreeSet<String>);

impl Stored for Lines {
    fn parse(text: &str) -> Result<Self> {
        anyhow::ensure!(!text.contains('['), "a bracket");
        Ok(Self(text.lines().map(str::to_owned).collect()))
    }
    fn text(&self) -> String {
        self.0.iter().map(|line| format!("{line}\n")).collect()
    }
    fn merge(&mut self, file: Self) {
        self.0.extend(file.0);
    }
}

fn note(shared: &mut Shared<Lines>, path: &Path, line: &str) {
    shared.change(|| Some(path.to_owned()), |lines| lines.0.insert(line.to_owned()));
}

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nfsmw-player-file-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("wins.toml")
}

fn drop_folder(file: &Path) {
    std::fs::remove_dir_all(file.parent().unwrap()).unwrap();
}

#[test]
fn a_damaged_file_is_put_aside_and_never_over_an_older_one() {
    let file = temp("damaged");
    assert!(read(&file, Lines::parse).unwrap().is_none(), "no file is empty");
    std::fs::write(&file, "first [").unwrap();
    assert!(read(&file, Lines::parse).unwrap().is_none());
    // Not even text.
    std::fs::write(&file, [0xFF, 0xFE, 0]).unwrap();
    assert!(read(&file, Lines::parse).unwrap().is_none());
    assert!(!file.exists());
    assert_eq!(std::fs::read(file.with_file_name("wins.toml.damaged")).unwrap(), b"first [");
    assert_eq!(std::fs::read(file.with_file_name("wins.toml.damaged-2")).unwrap(), [0xFF, 0xFE, 0]);
    drop_folder(&file);
}

#[test]
fn a_win_after_a_damaged_file_keeps_that_file() {
    let file = temp("win");
    std::fs::write(&file, "old [").unwrap();
    let mut shared = Shared::new(Lines(BTreeSet::new()));
    note(&mut shared, &file, "new");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "new\n");
    assert_eq!(std::fs::read_to_string(file.with_file_name("wins.toml.damaged")).unwrap(), "old [");
    drop_folder(&file);
}

#[test]
fn a_file_that_cannot_be_read_now_is_left_alone_and_joined_later() {
    let file = temp("locked");
    // A folder in its place cannot be read as a file, as a locked file cannot.
    std::fs::create_dir(&file).unwrap();
    let mut shared = Shared::new(Lines(BTreeSet::new()));
    note(&mut shared, &file, "new");
    assert!(file.is_dir(), "nothing took its place");
    assert_eq!(std::fs::read_dir(file.parent().unwrap()).unwrap().count(), 1);
    assert!(shared.view(|| Some(file.clone())).0.contains("new"), "the session still knows it");
    std::fs::remove_dir(&file).unwrap();
    std::fs::write(&file, "old\n").unwrap();
    assert_eq!(shared.view(|| Some(file.clone())).0.len(), 2);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), "new\nold\n");
    drop_folder(&file);
}
