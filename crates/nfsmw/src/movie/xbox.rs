//! Optional WMV picture track. VP6 stays current throughout, so neither startup nor a
//! missing codec nor a read failure can block the PC clock, subtitles or sound.

use std::path::PathBuf;
use std::sync::mpsc::{self, Receiver};

use blackbox_movie::{MovieHeader, YuvFrame};
use game_install::{GameDir, Provider};
use nfsmw_data::xbox_movies::{FILMS, Film, MOD_ID};

#[derive(Clone)]
pub(crate) struct Alternative {
    film: &'static Film,
    path: PathBuf,
    #[cfg(windows)]
    verified: std::sync::Arc<std::sync::OnceLock<Result<std::fs::File, String>>>,
}

pub(super) fn alternative(dir: &GameDir, file: &str) -> Option<Alternative> {
    let lower = file.to_ascii_lowercase();
    let stem = lower.strip_suffix("_english_ntsc.vp6")?;
    let film = FILMS.iter().find(|f| f.stem == stem)?;
    // A replacement VP6 always wins, including a player's upscaled intro.
    if dir.provider(&format!("MOVIES/{file}"))? != Provider::Install {
        return None;
    }
    let rel = format!("XBOX_MOVIES/{}", film.file());
    if dir.provider(&rel) != Some(Provider::Overlay(MOD_ID)) {
        if dir.has_layer(MOD_ID) {
            log::warn!("{stem}: imported picture unavailable, using the PC movie");
        }
        return None;
    }
    Some(Alternative {
        film,
        path: dir.resolve(&rel)?.to_owned(),
        #[cfg(windows)]
        verified: Default::default(),
    })
}

impl Alternative {
    pub(super) fn matches(&self, header: MovieHeader) -> bool {
        header.frame_count == self.film.pc_frames
            && (header.fps() - 30000. / 1001.).abs() <= 0.001
            && (header.width, header.height) == (1024, 512)
    }

    #[cfg(windows)]
    pub(crate) fn stem(&self) -> &'static str {
        self.film.stem
    }

    #[cfg(windows)]
    fn verify(&self) -> anyhow::Result<()> {
        self.verified
            .get_or_init(|| verify(self).map_err(|e| format!("{e:#}")))
            .as_ref()
            .map(|_| ())
            .map_err(|e| anyhow::anyhow!("{e}"))
    }

    #[cfg(windows)]
    pub(crate) fn audio(&self, send: impl FnMut(Vec<[i16; 6]>) -> bool) -> anyhow::Result<()> {
        self.verify()?;
        super::wmf::audio(&self.path, send)
    }
}

struct Frame {
    index: u32,
    image: YuvFrame,
}

pub(super) struct Pictures {
    queue: Receiver<Frame>,
    current: Option<Frame>,
    next: Option<Frame>,
}

impl Pictures {
    pub fn start(clip: Alternative, header: MovieHeader, first: u32) -> Option<Self> {
        let name = clip.film.stem;
        if !clip.matches(header) {
            log::warn!("{name}: different cut, using the PC movie");
            return None;
        }
        let (tx, queue) = mpsc::sync_channel(4);
        let spawn = std::thread::Builder::new().name("movie-wmv".into()).spawn(move || {
            if let Err(e) = decode(clip, first, &tx) {
                log::warn!("{name}: using the PC movie ({e:#})");
            }
        });
        if let Err(e) = spawn {
            log::warn!("{name}: using the PC movie ({e})");
            return None;
        }
        Some(Self { queue, current: None, next: None })
    }

    /// Keep a sample over a gap only when the next timestamp confirms it. If the
    /// decoder falls behind or stops, the caller already has this PC frame.
    pub fn at(&mut self, index: u32) -> Option<&YuvFrame> {
        loop {
            let next = self.next.take().or_else(|| self.queue.try_recv().ok())?;
            if next.index > index {
                self.next = Some(next);
                return self.current.as_ref().map(|f| &f.image);
            }
            let exact = next.index == index;
            self.current = Some(next);
            if exact {
                return self.current.as_ref().map(|f| &f.image);
            }
        }
    }
}

#[cfg(not(windows))]
fn decode(clip: Alternative, _first: u32, _tx: &mpsc::SyncSender<Frame>) -> anyhow::Result<()> {
    anyhow::bail!("{} needs Windows Media Foundation", clip.path.display())
}

#[cfg(windows)]
fn verify(clip: &Alternative) -> anyhow::Result<std::fs::File> {
    use anyhow::ensure;
    use sha2::{Digest, Sha256};
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    // Keep write and delete sharing disabled while Windows reads the verified file.
    let mut file = std::fs::File::options().read(true).share_mode(1).open(&clip.path)?;
    ensure!(file.metadata()?.len() == clip.film.bytes, "wrong WMV size");
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 256 * 1024];
    loop {
        let n = file.read(&mut buffer)?;
        if n == 0 {
            break;
        }
        hash.update(&buffer[..n]);
    }
    ensure!(format!("{:x}", hash.finalize()) == clip.film.sha256, "damaged WMV");
    Ok(file)
}

#[cfg(windows)]
fn decode(clip: Alternative, first: u32, tx: &mpsc::SyncSender<Frame>) -> anyhow::Result<()> {
    use anyhow::ensure;
    clip.verify()?;
    let mut count = 0;
    let mut cancelled = false;
    super::wmf::read(&clip.path, clip.film.size, |time, image| {
        count += 1;
        // Media Foundation timestamps are in 100 ns units. Unlike VP6, the console
        // does not store a separate sample for every repeated frame.
        let index = (time as f64 * 30000. / 10_010_000_000.).round() as u32;
        if index >= first && tx.send(Frame { index, image }).is_err() {
            cancelled = true;
            return false;
        }
        true
    })?;
    ensure!(cancelled || count == clip.film.samples, "short WMV stream ({count} samples)");
    Ok(())
}

#[cfg(test)]
#[path = "xbox_tests.rs"]
mod tests;
