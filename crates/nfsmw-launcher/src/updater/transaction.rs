//! Never rename the live launcher out of the way. A copy of the running version
//! waits for it to exit and atomically overwrites it last. A journal survives a power loss.
use super::package::{self, FILES, GAME, LAUNCHER, MANIFEST, Manifest, hash, plain};
use crate::play::without_terminal;
use anyhow::{Context, Result, bail, ensure};
use serde::{Deserialize, Serialize};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    time::{Duration, Instant},
};
use tempfile::{NamedTempFile, TempDir};

const PREFIX: &str = ".nfsmw-switch-";
const PENDING: &str = ".nfsmw-pending.json";
const RESTORED: &str = ".nfsmw-restored.json";
const PREVIOUS: &str = ".nfsmw-previous.json";
const WORKER: &str = "--finish-update";

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
struct Record {
    folder: String,
    before: String,
    after: String,
}

impl Record {
    fn read(root: &Path, key: &str) -> Result<Self> {
        let path = root.join(key);
        ensure!(plain(&path, false)? <= 1024, "Unexpected update record");
        let record: Self = serde_json::from_slice(&fs::read(path)?)?;
        record.validate(root)?;
        Ok(record)
    }

    fn validate(&self, root: &Path) -> Result<()> {
        let record = self;
        let suffix = record.folder.strip_prefix(PREFIX).context("Invalid update folder")?;
        ensure!(suffix.len() == 12 && suffix.bytes().all(|c| c.is_ascii_alphanumeric()), "Invalid update folder");
        ensure!(package::hex(&record.before, 64) && package::hex(&record.after, 64), "Invalid update record");
        plain(&root.join(&record.folder), true)?;
        Ok(())
    }

    fn save(&self, root: &Path, key: &str) -> Result<()> {
        let mut temp = NamedTempFile::new_in(root)?;
        serde_json::to_writer(&mut temp, self)?;
        temp.as_file().sync_all()?;
        temp.persist(root.join(key))?;
        Ok(())
    }

    fn previous(&self, root: &Path) -> Result<PathBuf> {
        let dir = root.join(&self.folder).join("old");
        plain(&dir, true)?;
        ensure!(hash(&dir.join(MANIFEST))? == self.before, "The backup changed.");
        Ok(dir)
    }
}

pub fn previous(root: &Path) -> Option<String> {
    let record = Record::read(root, PREVIOUS).ok()?;
    Some(Manifest::read(&record.previous(root).ok()?).ok()?.version)
}

fn files() -> impl Iterator<Item = &'static str> {
    [GAME, MANIFEST].into_iter().chain(FILES.into_iter().skip(1))
}

fn snapshot(source: &Path, out: &Path) -> Result<()> {
    let manifest = Manifest::read(source)?;
    manifest.verify(source)?;
    fs::create_dir(out)?;
    for name in files() {
        let mut copy = File::create_new(out.join(name))?;
        std::io::copy(&mut File::open(source.join(name))?.take(package::LIMIT + 1), &mut copy)?;
        copy.sync_all()?;
    }
    ensure!(Manifest::read(out)? == manifest, "The release changed during verification.");
    manifest.verify(out)
}

fn game_guard(root: &Path) -> Result<File> {
    let mut options = OpenOptions::new();
    options.write(true);
    // An executing Windows image cannot be opened for writing. Keep the incoming
    // image open across its rename to prevent it being started midway through a swap.
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1 | 4);
    }
    plain(&root.join(GAME), false)?;
    options.open(root.join(GAME)).context("Close the game before updating.")
}

fn lock(root: &Path) -> Result<File> {
    let path = root.join(".nfsmw-update.lock");
    if path.try_exists()? {
        plain(&path, false)?;
    }
    let file = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(path)?;
    file.try_lock().context("Another update is in progress.")?;
    Ok(file)
}

pub struct Prepared {
    dir: TempDir,
    record: Record,
}

pub fn stage(root: &Path) -> Result<TempDir> {
    game_guard(root)?;
    ensure!(!root.join(PENDING).try_exists()?, "Restart the launcher to finish the previous update.");
    Ok(tempfile::Builder::new().prefix(PREFIX).rand_bytes(12).tempdir_in(root)?)
}

pub fn prepare(root: &Path, dir: TempDir) -> Result<Prepared> {
    let old = dir.path().join("old");
    let new = dir.path().join("new");
    snapshot(root, &old)?;
    Manifest::read(&new)?.verify(&new)?;
    let record = Record {
        folder: dir.path().file_name().context("No update folder")?.to_string_lossy().into_owned(),
        before: hash(&old.join(MANIFEST))?,
        after: hash(&new.join(MANIFEST))?,
    };
    Ok(Prepared { dir, record })
}

pub fn restore(root: &Path) -> Result<Prepared> {
    let dir = stage(root)?;
    let old = Record::read(root, PREVIOUS)?.previous(root)?;
    snapshot(&old, &dir.path().join("new"))?;
    prepare(root, dir)
}

impl Prepared {
    /// The helper runs the current launcher from its verified backup. No downloaded
    /// code runs until the entire release has been verified and committed.
    pub fn handoff(self) -> Result<()> {
        let root = self.dir.path().parent().context("No install folder")?;
        let exe = self.dir.path().join("old").join(LAUNCHER);
        ensure!(hash(&exe)? == hash(&std::env::current_exe()?)?, "Please start the installed launcher.");
        let mut cmd = Command::new(exe);
        cmd.arg(WORKER).current_dir(root).stdin(Stdio::piped()).stdout(Stdio::piped());
        let mut child = without_terminal(&mut cmd).spawn()?;
        let mut pipe = child.stdin.take().context("Cannot start the update")?;
        writeln!(pipe, "{}", serde_json::to_string(&self.record)?)?;
        drop(pipe);
        let mut ok = [0];
        child.stdout.take().context("No reply")?.read_exact(&mut ok)?;
        ensure!(ok == [1], "The update could not start.");
        let _ = self.dir.keep();
        Ok(())
    }
}

fn install(root: &Path, record: &Record) -> Result<()> {
    let new = root.join(&record.folder).join("new");
    plain(&new, true)?;
    ensure!(hash(&new.join(MANIFEST))? == record.after, "The package changed.");
    let manifest = Manifest::read(&new)?;
    manifest.verify(&new)?;
    game_guard(root)?;
    let _incoming = game_guard(&new)?;
    record.save(root, PENDING)?;
    for name in files() {
        fs::rename(new.join(name), root.join(name))?;
    }
    manifest.verify(root)
}

fn rollback(root: &Path, record: &Record) -> Result<()> {
    let old = record.previous(root)?;
    let manifest = Manifest::read(&old)?;
    manifest.verify(&old)?;
    game_guard(root)?;
    let mut _incoming = None;
    for name in files() {
        if hash(&root.join(name)).ok() == Some(hash(&old.join(name))?) {
            continue;
        }
        let mut saved = NamedTempFile::new_in(root)?;
        std::io::copy(&mut File::open(old.join(name))?, &mut saved)?;
        saved.as_file().sync_all()?;
        if name == GAME {
            let path = saved.into_temp_path();
            _incoming = Some(OpenOptions::new().write(true).open(&path)?);
            fs::rename(&path, root.join(name))?;
            continue;
        }
        saved.persist(root.join(name))?;
    }
    manifest.verify(root)?;
    record.save(root, RESTORED)?;
    fs::remove_file(root.join(PENDING))?;
    Ok(())
}

/// Drop only files we created, never traverse arbitrary subdirectories.
fn retire(root: &Path, record: &Record) {
    let Ok(old) = record.previous(root) else { return };
    // An older helper may still be closing. Keep the manifest until its image can be removed.
    if fs::remove_file(old.join(LAUNCHER)).is_err() && old.join(LAUNCHER).exists() {
        return;
    }
    let dir = root.join(&record.folder);
    let new = dir.join("new");
    if plain(&new, true).is_ok() {
        for name in files() {
            let _ = fs::remove_file(new.join(name));
        }
        let _ = fs::remove_dir(new);
    }
    for name in files() {
        let _ = fs::remove_file(old.join(name));
    }
    let _ = fs::remove_dir(old);
    let _ = fs::remove_file(dir.join("ready"));
    let _ = fs::remove_dir(dir);
}

pub fn restored(root: &Path) -> bool {
    let Ok(record) = Record::read(root, RESTORED) else { return false };
    if root.join(PENDING).exists() || Record::read(root, PREVIOUS).is_ok_and(|prior| prior.folder == record.folder) {
        return false;
    }
    retire(root, &record);
    if !root.join(&record.folder).exists() {
        let _ = fs::remove_file(root.join(RESTORED));
    }
    true
}

fn commit(root: &Path, record: &Record) -> Result<()> {
    let prior = Record::read(root, PREVIOUS).ok();
    record.save(root, PREVIOUS)?;
    fs::remove_file(root.join(PENDING))?;
    if let Some(prior) = prior
        && prior.folder != record.folder
    {
        retire(root, &prior);
    }
    Ok(())
}

/// After an interrupted swap all files are either the new release or restored
/// from the previous verified snapshot before the launcher offers Play.
pub fn recover(root: &Path) -> Result<()> {
    if !root.join(PENDING).try_exists()? {
        return Ok(());
    }
    let _lock = lock(root)?;
    let record = Record::read(root, PENDING)?;
    if hash(&root.join(MANIFEST)).ok() == Some(record.after.clone())
        && Manifest::read(root).and_then(|m| m.verify(root)).is_ok()
    {
        return commit(root, &record);
    }
    rollback(root, &record)
}

fn launch(root: &Path, trial: bool) -> Result<Child> {
    let mut cmd = Command::new(root.join(LAUNCHER));
    cmd.current_dir(root).stdin(Stdio::null());
    if trial {
        cmd.arg("--updated");
    }
    Ok(without_terminal(&mut cmd).spawn()?)
}

fn switch(root: &Path, record: &Record) -> Result<()> {
    let start = Instant::now();
    while OpenOptions::new().write(true).open(root.join(LAUNCHER)).is_err() {
        ensure!(start.elapsed() < Duration::from_secs(30), "Close the other launcher window.");
        std::thread::sleep(Duration::from_millis(100));
    }
    install(root, record)?;
    let mut child = launch(root, true)?;
    let since = Instant::now();
    let ready = root.join(&record.folder).join("ready");
    loop {
        if ready.is_file() {
            commit(root, record)?;
            let _ = fs::remove_file(ready);
            return Ok(());
        }
        if child.try_wait()?.is_some() {
            bail!("The new launcher could not open.")
        }
        if since.elapsed() > Duration::from_secs(45) {
            child.kill()?;
            child.wait()?;
            bail!("The new launcher did not respond.")
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

pub fn ready(root: &Path) -> Result<()> {
    let record = Record::read(root, PENDING)?;
    File::create_new(root.join(&record.folder).join("ready"))?;
    Ok(())
}

pub fn worker() -> Result<()> {
    let exe = std::env::current_exe()?;
    let old = exe.parent().context("No backup")?;
    let root = old.parent().and_then(Path::parent).context("No install folder")?;
    let record: Record = serde_json::from_reader(std::io::stdin().take(1024))?;
    record.validate(root)?;
    ensure!(old == root.join(&record.folder).join("old") && exe == old.join(LAUNCHER), "Invalid update worker");
    let guard = lock(root)?;
    ensure!(!root.join(PENDING).try_exists()?, "Another update is in progress");
    plain(old, true)?;
    let manifest = Manifest::read(old)?;
    manifest.verify(old)?;
    ensure!(hash(&old.join(MANIFEST))? == record.before && Manifest::read(root)? == manifest, "Version changed");
    manifest.verify(root)?;
    game_guard(root)?;
    std::io::stdout().write_all(&[1])?;
    std::io::stdout().flush()?;
    if switch(root, &record).is_err() {
        if root.join(PENDING).try_exists()? {
            rollback(root, &record)?;
        }
        drop(guard);
        launch(root, false)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::updater::tests::write_release;
    fn setup(root: &Path) -> Prepared {
        write_release(root, "1.0.0");
        for name in ["mods/a.mod", "profile/save", "settings/config.toml"] {
            let path = root.join(name);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, "untouched").unwrap();
        }
        let dir = stage(root).unwrap();
        write_release(&dir.path().join("new"), "2.0.0");
        prepare(root, dir).unwrap()
    }
    fn check(root: &Path, expected: &str) {
        let manifest = Manifest::read(root).unwrap();
        assert_eq!(manifest.version, expected);
        manifest.verify(root).unwrap();
        for name in ["mods/a.mod", "profile/save", "settings/config.toml"] {
            assert_eq!(fs::read_to_string(root.join(name)).unwrap(), "untouched");
        }
    }

    #[test]
    fn install_and_go_back_leave_unmanaged_files_alone() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let first = setup(root);
        install(root, &first.record).unwrap();
        commit(root, &first.record).unwrap();
        check(root, "2.0.0");
        assert_eq!(previous(root).as_deref(), Some("1.0.0"));
        let second = restore(root).unwrap();
        install(root, &second.record).unwrap();
        commit(root, &second.record).unwrap();
        check(root, "1.0.0");
        assert_eq!(previous(root).as_deref(), Some("2.0.0"));
    }

    #[test]
    fn interruption_at_each_file_boundary_is_recoverable() {
        for n in 0..=files().count() {
            let dir = tempfile::tempdir().unwrap();
            let root = dir.path();
            let prepared = setup(root);
            prepared.record.save(root, PENDING).unwrap();
            for name in files().take(n) {
                fs::rename(prepared.dir.path().join("new").join(name), root.join(name)).unwrap();
            }
            recover(root).unwrap();
            let expected = match n == files().count() {
                true => "2.0.0",
                false => "1.0.0",
            };
            check(root, expected);
            assert!(!root.join(PENDING).exists());
            assert_eq!(restored(root), n < files().count());
            assert!(!restored(root));
        }
    }

    #[cfg(windows)]
    #[test]
    fn refuses_an_executable_held_open_for_play() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let prepared = setup(root);
        let _held = OpenOptions::new().read(true).share_mode(1).open(root.join(GAME)).unwrap();
        assert!(stage(root).is_err());
        assert!(install(root, &prepared.record).is_err());
        check(root, "1.0.0");
    }

    #[test]
    fn altered_staging_and_another_update_are_refused() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let prepared = setup(root);
        let _held = lock(root).unwrap();
        assert!(lock(root).is_err());
        fs::write(prepared.dir.path().join("new").join(GAME), "altered").unwrap();
        assert!(install(root, &prepared.record).is_err());
        check(root, "1.0.0");
    }
}
