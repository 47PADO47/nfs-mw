//! What a silent run would have sounded like, as a file: with `NFSMW_AUDIO_RECORD=<file.wav>` the silent output
//! (`silent.rs`) keeps what its mixer renders. It then follows the game's clock and not the wall's, so the sound fits a film
//! whose frames were each written at their own pace (`NFSMW_LAB_FRAME_SECONDS`, `docs/testing.md`).
use std::fs::File;
use std::io::{self, BufWriter, Seek, SeekFrom, Write};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU64, Ordering};

/// The bytes before the samples: the RIFF header, the format and the data's own header.
const HEADER: u32 = 44;
const CHANNELS: u16 = 2;

/// The game's clock, in microseconds.
static GAME: AtomicU64 = AtomicU64::new(0);

/// The file the run is recorded to, if any.
pub(super) fn wanted() -> Option<&'static PathBuf> {
    static FILE: OnceLock<Option<PathBuf>> = OnceLock::new();
    FILE.get_or_init(|| std::env::var_os("NFSMW_AUDIO_RECORD").map(PathBuf::from)).as_ref()
}

/// The game went on by `dt` seconds.
pub(super) fn advance(dt: f32) {
    GAME.fetch_add((f64::from(dt.max(0.0)) * 1e6) as u64, Ordering::Relaxed);
}

/// How long the game has run, in seconds.
pub(super) fn game_secs() -> f64 {
    GAME.load(Ordering::Relaxed) as f64 / 1e6
}

/// A 16-bit stereo WAV file that is whole after every [`Recorder::write`].
pub(super) struct Recorder<W: Write + Seek> {
    out: W,
    bytes: u32,
}

impl Recorder<BufWriter<File>> {
    pub(super) fn create(path: &PathBuf, rate: u32) -> io::Result<Self> {
        Self::new(BufWriter::new(File::create(path)?), rate)
    }
}

impl<W: Write + Seek> Recorder<W> {
    fn new(mut out: W, rate: u32) -> io::Result<Self> {
        let frame = CHANNELS * 2;
        out.write_all(b"RIFF\0\0\0\0WAVEfmt ")?;
        out.write_all(&16u32.to_le_bytes())?;
        out.write_all(&1u16.to_le_bytes())?;
        out.write_all(&CHANNELS.to_le_bytes())?;
        out.write_all(&rate.to_le_bytes())?;
        out.write_all(&(rate * u32::from(frame)).to_le_bytes())?;
        out.write_all(&frame.to_le_bytes())?;
        out.write_all(&16u16.to_le_bytes())?;
        out.write_all(b"data\0\0\0\0")?;
        Ok(Self { out, bytes: 0 })
    }

    /// Adds `samples`, left and right in turn.
    pub(super) fn write(&mut self, samples: &[f32]) -> io::Result<()> {
        for sample in samples {
            self.out.write_all(&((sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes())?;
        }
        self.bytes += samples.len() as u32 * 2;
        self.size(4, self.bytes + HEADER - 8)?;
        self.size(u64::from(HEADER - 4), self.bytes)?;
        self.out.seek(SeekFrom::End(0))?;
        Ok(())
    }

    fn size(&mut self, at: u64, bytes: u32) -> io::Result<()> {
        self.out.seek(SeekFrom::Start(at))?;
        self.out.write_all(&bytes.to_le_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_recording_is_a_whole_file_after_each_write() {
        let mut file = Recorder::new(io::Cursor::new(Vec::new()), 48_000).unwrap();
        for _ in 0..3 {
            file.write(&[0.0, 0.5, -2.0, 1.0]).unwrap();
        }
        let bytes = file.out.into_inner();
        assert_eq!(bytes.len(), HEADER as usize + 24);
        assert_eq!((&bytes[..4], &bytes[8..12], &bytes[36..40]), (&b"RIFF"[..], &b"WAVE"[..], &b"data"[..]));
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize, bytes.len() - 8);
        assert_eq!(u32::from_le_bytes(bytes[40..44].try_into().unwrap()), 24);
        assert_eq!(i16::from_le_bytes(bytes[48..50].try_into().unwrap()), -32767, "held to the scale");
    }
}
