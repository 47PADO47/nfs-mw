//! What the player has done in Palmont (`docs/specs/palmont-progress.md`): `palmont.toml` in the `mods` folder of the career
//! profile. The profile itself, which the original game can read too, is not touched. No file means nothing done.

use std::collections::BTreeMap;
use std::fs;
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard, PoisonError};

use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};

use crate::career::{CareerHandle, ProfileDir};

const FILE: &str = "palmont.toml";
const VERSION: u32 = 1;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Progress {
    version: u32,
    /// Races won in Palmont, from the street and from the menu, duels included.
    pub wins: u32,
    /// The ids of the duels won.
    #[serde(default)]
    duels: Vec<String>,
    /// The messages that arrived, oldest first.
    #[serde(default)]
    messages: Vec<Received>,
    /// By event id.
    #[serde(default)]
    races: BTreeMap<String, Record>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Received {
    pub id: String,
    #[serde(default)]
    pub read: bool,
    /// Kept, so that a deleted message does not arrive again.
    #[serde(default)]
    pub deleted: bool,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Record {
    pub wins: u32,
    /// Whether the cash of the first win is paid. A win from the menu pays nothing and leaves it to be won.
    #[serde(default)]
    pub paid: bool,
    /// Seconds from the start to the finish.
    pub best: Option<f32>,
}

impl Default for Progress {
    fn default() -> Self {
        Self { version: VERSION, wins: 0, duels: Vec::new(), messages: Vec::new(), races: BTreeMap::new() }
    }
}

impl Progress {
    /// The progress of the loaded profile; `None` without a profile, or when its file cannot be used.
    pub fn load() -> Option<Self> {
        report(path().and_then(|path| path.map(|path| unsaved().current(&path)).transpose()))
    }

    /// Notes what a race of the loaded profile brought. While the career is played this is written when the career is
    /// saved, as the cash of the race is, so that neither is kept without the other. `None`, with nothing changed, when it
    /// is not possible.
    pub fn earn<R>(change: impl Fn(&mut Self) -> R) -> Option<R> {
        let played = CareerHandle::shared().is_active();
        report(path().and_then(|path| path.map(|path| unsaved().earn(&path, played, change)).transpose()))
    }

    /// Notes what became of a message, and writes it at once. `None`, with nothing changed, when it is not possible.
    pub fn note<R>(change: impl Fn(&mut Self) -> R) -> Option<R> {
        report(path().and_then(|path| path.map(|path| unsaved().note(&path, change)).transpose()))
    }

    fn update_at<R>(path: &Path, change: impl FnOnce(&mut Self) -> R) -> Result<R> {
        let mut progress = Self::read(path)?;
        let result = change(&mut progress);
        progress.write(path)?;
        Ok(result)
    }

    /// A damaged file is put aside and the progress starts again. A file of a newer build is an error, and stays as it is.
    fn read(path: &Path) -> Result<Self> {
        let text = match fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) if e.kind() == ErrorKind::InvalidData => String::from("damaged"),
            Err(e) => return Err(e).with_context(|| format!("reading {}", path.display())),
        };
        let version = text.parse::<toml::Table>().ok().and_then(|t| t.get("version").and_then(toml::Value::as_integer));
        ensure!(version.is_none_or(|version| version <= i64::from(VERSION)), "{FILE} is from a newer version");
        match toml::from_str(&text) {
            Ok(progress) => Ok(progress),
            Err(e) => {
                let aside = path.with_extension("toml.damaged");
                fs::rename(path, &aside).with_context(|| format!("putting the damaged {FILE} aside"))?;
                log::error!("{FILE} is damaged and is kept as {}: {e}", aside.display());
                Ok(Self::default())
            }
        }
    }

    fn write(&self, path: &Path) -> Result<()> {
        let folder = path.parent().context("the progress has no folder")?;
        fs::create_dir_all(folder).with_context(|| format!("creating {}", folder.display()))?;
        let temporary = path.with_extension("toml.tmp");
        let text = toml::to_string(self)?;
        // On the disk before it replaces the file, so that a power cut leaves one of the two whole.
        fs::File::create(&temporary)
            .and_then(|mut file| file.write_all(text.as_bytes()).and_then(|()| file.sync_all()))
            .with_context(|| format!("writing {}", temporary.display()))?;
        fs::rename(&temporary, path).with_context(|| format!("replacing {}", path.display()))
    }

    /// Notes a finished race; `pays` when a career is played. Returns whether it is the first win on it that pays.
    pub fn finish(&mut self, event: &str, won: bool, time: Option<f32>, pays: bool) -> bool {
        let record = self.races.entry(event.to_owned()).or_default();
        if let Some(time) = time.filter(|time| time.is_finite() && *time > 0.0) {
            record.best = Some(record.best.map_or(time, |best| best.min(time)));
        }
        if !won {
            return false;
        }
        record.wins = record.wins.saturating_add(1);
        self.wins = self.wins.saturating_add(1);
        pays && !std::mem::replace(&mut record.paid, true)
    }

    pub fn has_won_duel(&self, id: &str) -> bool {
        self.duels.iter().any(|won| won == id)
    }

    /// Notes a won duel. Returns whether it is the first time.
    pub fn win_duel(&mut self, id: &str) -> bool {
        let first = !self.has_won_duel(id);
        if first {
            self.duels.push(id.to_owned());
        }
        first
    }

    pub fn has_message(&self, id: &str) -> bool {
        self.messages.iter().any(|message| message.id == id)
    }

    pub fn deliver(&mut self, id: &str) {
        if !self.has_message(id) {
            self.messages.push(Received { id: id.to_owned(), read: false, deleted: false });
        }
    }

    pub fn messages(&self) -> &[Received] {
        &self.messages
    }

    pub fn message_mut(&mut self, id: &str) -> Option<&mut Received> {
        self.messages.iter_mut().find(|message| message.id == id)
    }
}

/// What the played career has earned since it was last saved, and the file it belongs in.
#[derive(Default)]
struct Unsaved(Option<(PathBuf, Progress)>);

impl Unsaved {
    fn of(&mut self, path: &Path) -> Option<&mut Progress> {
        self.0.as_mut().filter(|(of, _)| of == path).map(|(_, progress)| progress)
    }

    fn current(&mut self, path: &Path) -> Result<Progress> {
        self.of(path).map_or_else(|| Progress::read(path), |progress| Ok(progress.clone()))
    }

    fn earn<R>(&mut self, path: &Path, played: bool, change: impl Fn(&mut Progress) -> R) -> Result<R> {
        // A menu race counts immediately even when the loaded career still has unsaved earnings.
        if !played {
            return self.note(path, change);
        }
        if let Some(progress) = self.of(path) {
            return Ok(change(progress));
        }
        let mut progress = Progress::read(path)?;
        let result = change(&mut progress);
        self.0 = Some((path.to_owned(), progress));
        Ok(result)
    }

    fn note<R>(&mut self, path: &Path, change: impl Fn(&mut Progress) -> R) -> Result<R> {
        let written = Progress::update_at(path, &change)?;
        Ok(self.of(path).map_or(written, change))
    }

    fn save_with(&mut self, path: &Path, commit: impl FnOnce(Option<(&str, &[u8])>) -> Result<()>) -> Result<()> {
        let Some(progress) = self.of(path) else { return commit(None) };
        let text = toml::to_string(progress)?;
        commit(Some((FILE, text.as_bytes())))?;
        self.0 = None;
        Ok(())
    }
}

/// Never held while the career's lock is asked for: a career is saved with its lock held.
fn unsaved() -> MutexGuard<'static, Unsaved> {
    static UNSAVED: Mutex<Unsaved> = Mutex::new(Unsaved(None));
    UNSAVED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Keep the pending earnings until the profile and all its extensions have committed together.
pub(crate) fn save_with(folder: &Path, commit: impl FnOnce(Option<(&str, &[u8])>) -> Result<()>) -> Result<()> {
    unsaved().save_with(&folder.join(FILE), commit)
}

/// Another career is loaded, or the same one from its file: what was earned and not saved is gone, as its cash is.
pub fn career_replaced() {
    unsaved().0 = None;
}

fn report<R>(result: Result<Option<R>>) -> Option<R> {
    result.unwrap_or_else(|e| {
        log::warn!("the progress in Palmont cannot be used: {e:#}");
        None
    })
}

/// The file of the loaded profile; `None` without one.
fn path() -> Result<Option<PathBuf>> {
    let Some(alias) = CareerHandle::shared().with_loaded(|career| career.alias.clone()) else { return Ok(None) };
    let profiles = ProfileDir::default_dir().context("there is no folder for profiles")?;
    // A previous rollback or journal cleanup may have failed. Recover before an independent menu or mail write.
    profiles.recover_extensions(&alias)?;
    Ok(Some(profiles.mod_data_dir(&alias)?.join(FILE)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of the test's own, removed when it ends.
    struct Scratch(PathBuf);

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn file(test: &str) -> (Scratch, PathBuf) {
        let dir = Scratch(std::env::temp_dir().join(format!("nfsmw-palmont-{test}-{}", std::process::id())));
        let _ = fs::remove_dir_all(&dir.0);
        let file = dir.0.join("mods").join(FILE);
        (dir, file)
    }

    #[test]
    fn a_read_only_progress_file_blocks_cash_and_preserves_the_win_for_retry() {
        use nfsmw_career::save::{ProfileSave, layout::PROFILE_LEN};

        let (scratch, _) = file("retry");
        let profiles = ProfileDir::new(&scratch.0);
        let alias = "PLAYER";
        let folder = profiles.mod_data_dir(alias).unwrap();
        let path = folder.join(FILE);
        let garage = folder.join("garage.toml");
        let mut profile = ProfileSave::from_profile_buffer(&vec![0; PROFILE_LEN]).unwrap();
        let old = profile.to_bytes();
        let mut settings = profile.settings().unwrap();
        settings.cash = 500;
        profile.set_settings(&settings).unwrap();
        let paid = profile.to_bytes();
        profiles.write_with_extension(alias, &old, "garage.toml", b"old").unwrap();
        Progress::default().write(&path).unwrap();
        let mut pending = Unsaved::default();
        let win = |p: &mut Progress| p.finish("street", true, None, true);
        assert!(pending.earn(&path, true, win).unwrap());
        let permissions = fs::metadata(&path).unwrap().permissions();
        let mut locked = permissions.clone();
        locked.set_readonly(true);
        fs::set_permissions(&path, locked).unwrap();
        let save = |pending: &mut Unsaved, extra: Option<(&str, &[u8])>| {
            pending.save_with(&path, |data| profiles.write_bundle(alias, &paid, extra, data))
        };
        let purchase = Some(("garage.toml", b"new".as_slice()));
        for extra in [None, purchase] {
            assert!(save(&mut pending, extra).is_err());
            assert_eq!(profiles.read(alias).unwrap(), old);
            assert_eq!(Progress::read(&path).unwrap().wins, 0);
            assert_eq!(fs::read(&garage).unwrap(), b"old");
            assert!(!win(&mut pending.current(&path).unwrap()), "a retry cannot earn another first win");
        }
        fs::set_permissions(&path, permissions).unwrap();
        save(&mut pending, purchase).unwrap();
        assert!(pending.0.is_none());
        assert_eq!(profiles.read(alias).unwrap(), paid);
        assert_eq!(fs::read(&garage).unwrap(), b"new");
        let mut reloaded = Progress::read(&path).unwrap();
        assert_eq!(reloaded.wins, 1);
        assert!(!win(&mut reloaded), "the first win has already paid after reload");
    }

    #[test]
    fn progress_is_kept_from_one_session_to_the_next() {
        let (_dir, file) = file("kept");
        assert_eq!(Progress::read(&file).unwrap(), Progress::default(), "no file means nothing done");
        let first = Progress::update_at(&file, |p| {
            p.deliver("hello");
            p.win_duel("someone");
            [p.finish("palmont.2.1.1", true, Some(90.0), true), p.finish("palmont.2.1.1", true, Some(80.0), true)]
        });
        assert_eq!(first.unwrap(), [true, false]);
        let read = Progress::read(&file).unwrap();
        assert_eq!((read.wins, read.races["palmont.2.1.1"]), (2, Record { wins: 2, paid: true, best: Some(80.0) }));
        assert!(read.has_message("hello") && read.has_won_duel("someone"));
    }

    #[test]
    fn maximum_stored_wins_do_not_wrap_or_panic_on_the_next_win() {
        let text = "version = 1\nwins = 4294967295\n[races.street]\nwins = 4294967295";
        let mut progress: Progress = toml::from_str(text).unwrap();
        assert!(progress.finish("street", true, None, true));
        assert_eq!((progress.wins, progress.races["street"].wins), (u32::MAX, u32::MAX));
    }

    #[test]
    fn a_lost_race_counts_its_time_only() {
        let mut progress = Progress::default();
        assert!(!progress.finish("palmont.2.1.1", false, Some(90.0), true));
        assert!(!progress.finish("palmont.2.1.1", false, None, true));
        assert_eq!((progress.wins, progress.races["palmont.2.1.1"].best), (0, Some(90.0)));
    }

    #[test]
    fn a_win_from_the_menu_leaves_the_first_wins_cash() {
        let mut progress = Progress::default();
        let paid = [false, true, true].map(|pays| progress.finish("palmont.2.1.1", true, None, pays));
        assert_eq!((paid, progress.wins), ([false, true, false], 3));
    }

    #[test]
    fn what_a_played_career_earns_is_written_when_it_is_saved() {
        let (_dir, file) = file("unsaved");
        let mut unsaved = Unsaved::default();
        unsaved.earn(&file, true, |p| p.win_duel("someone")).unwrap();
        unsaved.note(&file, |p| p.deliver("hello")).unwrap();
        assert!(unsaved.current(&file).unwrap().has_won_duel("someone"));
        let written = Progress::read(&file).unwrap();
        assert!(!written.has_won_duel("someone") && written.has_message("hello"), "a message is written at once");

        unsaved
            .save_with(&file.with_file_name("another career.toml"), |pending| {
                assert!(pending.is_none());
                Ok(())
            })
            .unwrap();
        assert!(!Progress::read(&file).unwrap().has_won_duel("someone"));
        unsaved.save_with(&file, |data| Ok(fs::write(&file, data.unwrap().1)?)).unwrap();
        let written = Progress::read(&file).unwrap();
        assert!(written.has_won_duel("someone") && written.has_message("hello"));

        unsaved.earn(&file, false, |p| p.finish("palmont.2.1.1", true, None, false)).unwrap();
        assert_eq!(Progress::read(&file).unwrap().wins, 1, "a menu race is written at once");
    }

    #[test]
    fn a_menu_win_is_saved_without_banking_pending_career_earnings() {
        let (_dir, file) = file("menu-win");
        let mut pending = Unsaved::default();
        pending.earn(&file, true, |p| p.finish("street", true, None, true)).unwrap();
        pending.earn(&file, false, |p| p.finish("menu", true, None, false)).unwrap();
        let saved = Progress::read(&file).unwrap();
        assert_eq!(saved.wins, 1);
        assert_eq!(saved.races["menu"].wins, 1);
        assert!(!saved.races.contains_key("street"));
        pending.save_with(&file, |data| Ok(fs::write(&file, data.unwrap().1)?)).unwrap();
        let both = Progress::read(&file).unwrap();
        assert_eq!(both.wins, 2);
        assert!(both.races["street"].paid && !both.races["menu"].paid);
    }

    #[test]
    fn a_damaged_file_is_put_aside() {
        let (_dir, file) = file("damaged");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "version = 1\nwins = \"many\"").unwrap();
        assert_eq!(Progress::read(&file).unwrap(), Progress::default());
        assert!(!file.exists() && file.with_extension("toml.damaged").exists());
    }

    #[test]
    fn a_newer_file_is_left_alone() {
        let (_dir, file) = file("newer");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        let text = "version = 2\nwins = 5\n";
        fs::write(&file, text).unwrap();
        assert!(Progress::update_at(&file, |p| p.wins = 0).is_err());
        assert_eq!(fs::read_to_string(&file).unwrap(), text);
    }
}
