//! A scan publishes one immutable library to the jukebox and radio. Only the worker touches media.
use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;
use std::sync::mpsc::{SyncSender, sync_channel};
use std::sync::{Arc, Mutex, OnceLock};

use ea_audio::mus::{Chain, Mpf};
use serde::{Deserialize, Serialize};

use super::{Caption, Library, caption, carbon, decode};
use crate::modding::content::music_sources;
use crate::settings::{CustomMode, CustomMusic, Settings, eatrax::Mode};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Group {
    Carbon,
    Personal,
    Mods,
}

#[derive(Debug, Clone)]
pub(super) enum Media {
    File(PathBuf),
    Carbon { path: PathBuf, mpf: Arc<Mpf>, chain: Arc<Chain> },
}

#[derive(Debug)]
pub(crate) struct Track {
    pub key: String,
    pub group: Group,
    pub caption: Caption,
    pub seconds: f32,
    pub(super) rate: u32,
    pub(super) media: Media,
}

#[derive(Default, Debug, Clone)]
pub(crate) struct Catalog {
    pub tracks: Vec<Arc<Track>>,
    pub modes: Vec<Mode>,
    // Contexts may list the same files in different orders.
    order: [Vec<usize>; 2],
    pub(in crate::audio::radio) rotation: CustomMode,
    pub(in crate::audio::radio) fade: f32,
}

impl Catalog {
    #[cfg(test)]
    pub(crate) fn fixture(groups: &[Group]) -> Self {
        let tracks = groups
            .iter()
            .enumerate()
            .map(|(i, &group)| {
                Arc::new(Track {
                    key: format!("test:{i}"),
                    group,
                    caption: Caption {
                        title: format!("Track {i}"),
                        artist: "Test Artist".into(),
                        album: String::new(),
                    },
                    seconds: 1.0,
                    rate: 8000,
                    media: Media::File(PathBuf::new()),
                })
            })
            .collect();
        Self { tracks, modes: vec![Mode::Both; groups.len()], ..Self::default() }
    }

    pub(in crate::audio::radio) fn files(config: &CustomMusic, library: Library) -> Self {
        let mut result = Self { rotation: config.mode, fade: config.fade_ms as f32 / 1000.0, ..Self::default() };
        let mut index = vec![None; library.tracks.len()];
        for (n, file) in library.tracks.iter().enumerate() {
            let (tags, rate, length) = match decode::probe(&file.path) {
                Ok(data) => data,
                Err(e) => {
                    log::warn!("skipping unreadable song: {e}");
                    continue;
                }
            };
            let group = match n < library.first_mod {
                true => Group::Personal,
                false => Group::Mods,
            };
            index[n] = Some(result.tracks.len());
            result.tracks.push(Arc::new(Track {
                key: format!("file:{}", std::fs::canonicalize(&file.path).as_deref().unwrap_or(&file.path).display()),
                group,
                caption: caption(file, &tags),
                seconds: length.or(file.length_secs).unwrap_or_default(),
                rate,
                media: Media::File(file.path.clone()),
            }));
        }
        let mut flags = vec![[false; 2]; result.tracks.len()];
        for (list, numbers) in library.lists.iter().enumerate() {
            for n in numbers.iter().filter_map(|&n| index[n]) {
                result.order[list].push(n);
                flags[n][list] = true;
            }
        }
        result.modes = flags.into_iter().map(|[a, b]| Mode::default_for((a, b))).collect();
        result
    }

    fn scan() -> Self {
        let config = CustomMusic::load();
        let mut folders = Vec::new();
        if let Some(path) = music_folder() {
            if let Err(error) = std::fs::create_dir_all(&path) {
                log::warn!("cannot create the Music folder: {error}");
            }
            folders.push(path);
        }
        folders.extend(folder());
        let library = Library::scan(&config, music_sources(), &folders);
        let mut result = Self::files(&config, library);
        match carbon::linked() {
            Ok(tracks) => {
                for track in tracks {
                    result.tracks.push(Arc::new(track));
                    result.modes.push(Mode::Both);
                }
            }
            Err(error) => log::warn!("no linked songs: {error:#}"),
        }
        if !config.enabled && result.tracks.iter().any(|t| t.group != Group::Mods) {
            result.rotation = CustomMode::Mix;
            result.fade = 0.08;
        }
        result
    }

    pub(in crate::audio::radio) fn lists(&self) -> [Vec<usize>; 2] {
        std::array::from_fn(|list| {
            let mut selected: Vec<_> = self
                .modes
                .iter()
                .map(|mode| match list {
                    0 => mode.menu(),
                    _ => mode.in_game(),
                })
                .collect();
            self.order[list]
                .iter()
                .copied()
                .chain(0..self.tracks.len())
                .filter(|&n| std::mem::take(&mut selected[n]))
                .collect()
        })
    }

    fn restore(&mut self, choices: &Choices) {
        for (track, mode) in self.tracks.iter().zip(&mut self.modes) {
            if let Some(saved) = choices.modes.get(&track.key).copied().and_then(Mode::from_code) {
                *mode = saved;
            }
        }
    }

    pub(in crate::audio::radio) fn indices(&self) -> HashMap<&str, usize> {
        self.tracks.iter().enumerate().map(|(i, t)| (t.key.as_str(), i)).collect()
    }
}

#[derive(Default, Serialize, Deserialize)]
#[serde(default)]
struct Choices {
    folder: Option<PathBuf>,
    modes: BTreeMap<String, i64>,
}

fn music_folder() -> Option<PathBuf> {
    Some(Settings::config_path()?.parent()?.join("Music"))
}

fn file() -> Option<PathBuf> {
    Some(Settings::config_path()?.with_file_name("music_library.toml"))
}

impl Choices {
    fn load() -> Self {
        file()
            .and_then(|path| std::fs::read_to_string(path).ok())
            .and_then(|s| toml::from_str(&s).ok())
            .unwrap_or_default()
    }

    fn save(&self) -> anyhow::Result<()> {
        let path = file().ok_or_else(|| anyhow::anyhow!("no profile folder"))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        save_store::replace_file(&path, toml::to_string(self)?.as_bytes())?;
        Ok(())
    }
}

#[derive(Default)]
struct State {
    choices: Choices,
    current: Arc<Catalog>,
}

fn state() -> &'static Mutex<State> {
    static STATE: OnceLock<Mutex<State>> = OnceLock::new();
    STATE.get_or_init(|| Mutex::new(State { choices: Choices::load(), ..State::default() }))
}

pub(crate) fn snapshot() -> Arc<Catalog> {
    state().lock().expect("library lock").current.clone()
}

/// The bounded channel coalesces repeated requests while a scan is already under way.
pub(crate) fn refresh() {
    static SCAN: OnceLock<SyncSender<()>> = OnceLock::new();
    let sender = SCAN.get_or_init(|| {
        let (sender, receiver) = sync_channel(1);
        std::thread::Builder::new()
            .name("music-library".into())
            .spawn(move || {
                while receiver.recv().is_ok() {
                    let mut catalog = Catalog::scan();
                    let mut state = state().lock().expect("library lock");
                    catalog.restore(&state.choices);
                    log::info!("EA Trax: {} additional songs", catalog.tracks.len());
                    state.current = Arc::new(catalog);
                }
            })
            .expect("start the library worker");
        sender
    });
    let _ = sender.try_send(());
}

pub(crate) fn change(catalog: &Arc<Catalog>, indices: impl IntoIterator<Item = usize>, mode: Mode) -> Arc<Catalog> {
    let mut state = state().lock().expect("library lock");
    for i in indices {
        state.choices.modes.insert(catalog.tracks[i].key.clone(), mode.code());
    }
    // A rescan may have published a shorter list since the last frame. Save by the
    // displayed IDs, but never combine the new indices with the old screen rows.
    let same = Arc::ptr_eq(catalog, &state.current);
    let State { choices, current } = &mut *state;
    Arc::make_mut(current).restore(choices);
    if let Err(error) = choices.save() {
        log::warn!("cannot save music choices: {error}");
    }
    if same { current.clone() } else { catalog.clone() }
}

pub(crate) fn folder() -> Option<PathBuf> {
    state().lock().expect("library lock").choices.folder.clone()
}

pub(crate) fn set_folder(folder: Option<PathBuf>) {
    {
        let mut state = state().lock().expect("library lock");
        state.choices.folder = folder;
        if let Err(error) = state.choices.save() {
            log::warn!("cannot save the music folder: {error}");
        }
    }
    refresh();
}

pub(crate) fn open_folder() {
    let Some(path) = music_folder() else { return };
    if let Err(error) = std::fs::create_dir_all(&path).and_then(|()| open::that_detached(path)) {
        log::warn!("cannot open the Music folder: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_files::{folder as scratch, write_wav};
    use super::*;

    #[test]
    fn refresh_retains_choices_when_files_move_in_and_out_of_the_list() {
        let dir = scratch("music-refresh");
        let config = CustomMusic::default();
        let scan = || Catalog::files(&config, Library::scan(&config, &[], std::slice::from_ref(&dir)));
        let file = write_wav(&dir, "later", 8000, 1, 80);
        let mut choices = Choices::default();
        choices.modes.insert(scan().tracks[0].key.clone(), Mode::Menu.code());
        let choices: Choices = toml::from_str(&toml::to_string(&choices).unwrap()).unwrap();
        std::fs::remove_file(file).unwrap();
        assert!(scan().tracks.is_empty());
        write_wav(&dir, "first", 8000, 1, 80);
        write_wav(&dir, "later", 8000, 1, 80);
        let mut catalog = scan();
        catalog.restore(&choices);
        assert_eq!(catalog.modes, [Mode::Both, Mode::Menu]);
        assert_eq!(catalog.lists(), [vec![0, 1], vec![0]]);
    }

    #[test]
    fn a_library_larger_than_the_licensed_mask_keeps_every_choice() {
        let dir = scratch("music-many");
        for i in 0..143 {
            write_wav(&dir, &format!("{i:03}"), 8000, 1, 80);
        }
        let config = CustomMusic::default();
        let library = Library::scan(&config, &[], &[dir.clone(), dir.join(".")]);
        let mut catalog = Catalog::files(&config, library);
        assert_eq!(catalog.tracks.len(), 143);
        catalog.modes.fill(Mode::Off);
        catalog.modes[142] = Mode::InGame;
        assert_eq!(catalog.lists(), [vec![], vec![142]]);
        assert_eq!(catalog.tracks[142].caption.title, "142");
    }

    #[test]
    #[ignore = "generated 2-second full-level tagged test tones in MUSIC_TEST_DIR"]
    fn generated_song_meters() {
        let path = PathBuf::from(std::env::var_os("MUSIC_TEST_DIR").unwrap());
        let config = CustomMusic::default();
        let catalog = Catalog::files(&config, Library::scan(&config, &[], &[path]));
        assert_eq!(catalog.tracks.len(), 4);
        for (i, t) in catalog.tracks.iter().enumerate() {
            assert_eq!(t.caption.title, format!("Channel {}", i + 1));
            assert_eq!(t.caption.artist, "Test Signal");
            assert_eq!(t.caption.album, "Meter Check");
            let stream = t.start().unwrap();
            let frames: Vec<_> = stream.blocks.into_iter().flatten().collect();
            let rms = (frames.iter().map(|f| f.left * f.left).sum::<f32>() / frames.len() as f32).sqrt();
            println!("input {}: {} frames, RMS {rms:.4}", i + 1, frames.len());
            assert!(frames.len() > stream.sample_rate as usize);
            assert!((0.22..0.30).contains(&rms));
        }
    }
}
