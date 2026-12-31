//! Plays one custom file: a decoder thread reads the file and sends its frames in blocks, as the EA Trax songs are sent
//! (`crate::audio::radio::stream`). The decoder is symphonia, for MP3, Ogg Vorbis, FLAC and WAV, and for the `.SPS`
//! songs of the 2012 game, which are repacked to MP3 in memory first (`docs/specs/custom-music.md`, section 4).

use std::fs::File;
use std::io::Cursor;
use std::path::Path;

use kira::Frame;
use symphonia::core::codecs::CodecParameters;
use symphonia::core::codecs::audio::{AudioCodecParameters, AudioDecoder, AudioDecoderOptions};
use symphonia::core::errors::{Error, Result as DecodeResult};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader};
use symphonia::core::io::{MediaSource, MediaSourceStream, MediaSourceStreamOptions};
use symphonia::core::meta::{MetadataOptions, StandardTag};
use symphonia::core::packet::Packet;

use crate::audio::radio::stream::Block;

/// The length of a block in seconds of frames, as the EA Trax blocks are.
const BLOCK_SECS: f64 = 0.2;

/// What the file says about itself. Blank or missing texts are `None`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tags {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
}

pub(super) fn probe(path: &Path) -> Result<(Tags, u32, Option<f32>), String> {
    let mut stream = Stream::prepare(path)?;
    if path.extension().is_some_and(|ext| ext.eq_ignore_ascii_case("wav")) {
        let _ = super::wave::supplement(path, &mut stream.tags);
    }
    Ok((stream.tags, stream.sample_rate, stream.length_secs))
}

pub(super) fn stream(path: &Path, rate: u32, send: impl FnMut(Block) -> bool) -> Result<(), String> {
    let stream = Stream::prepare(path)?;
    if stream.sample_rate != rate {
        return Err("the sample rate changed since the last scan".into());
    }
    stream.play(send);
    Ok(())
}

/// A probed file with its decoder, made on the decoder thread (the symphonia objects stay there).
struct Stream {
    path: String,
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    track_id: u32,
    sample_rate: u32,
    length_secs: Option<f32>,
    tags: Tags,
    /// Samples of the packet being decoded, interleaved.
    samples: Vec<f32>,
}

impl Stream {
    fn prepare(path: &Path) -> Result<Self, String> {
        let shown = path.display().to_string();
        let (media, extension) = open_media(path, &shown)?;
        let mut hint = Hint::new();
        if !extension.is_empty() {
            hint.with_extension(&extension);
        }
        let source = MediaSourceStream::new(media, MediaSourceStreamOptions::default());
        let mut format = symphonia::default::get_probe()
            .probe(&hint, source, FormatOptions::default(), MetadataOptions::default())
            .map_err(|e| format!("{shown}: {e}"))?;
        let tags = read_tags(format.as_mut());
        let (track_id, params, frames) =
            audio_track(format.as_ref()).ok_or_else(|| format!("{shown}: no audio track"))?;
        let sample_rate = params.sample_rate.ok_or_else(|| format!("{shown}: the sample rate is unknown"))?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(&params, &AudioDecoderOptions::default())
            .map_err(|e| format!("{shown}: {e}"))?;
        let length_secs = frames.map(|frames| (frames as f64 / f64::from(sample_rate.max(1))) as f32);
        Ok(Self { path: shown, format, decoder, track_id, sample_rate, length_secs, tags, samples: Vec::new() })
    }

    /// Decode the audio track and send blocks of about `BLOCK_SECS` until the end, an error, or a gone receiver.
    fn play(mut self, mut send: impl FnMut(Block) -> bool) {
        let target = (f64::from(self.sample_rate) * BLOCK_SECS).ceil() as usize;
        let mut block: Block = Vec::with_capacity(target);
        while let Some(packet) = self.next_packet() {
            if packet.track_id != self.track_id {
                continue;
            }
            let channels = match decode_into(self.decoder.as_mut(), &packet, &mut self.samples) {
                Ok(channels) => channels,
                // A damaged packet is skipped; the next one may decode.
                Err(Error::DecodeError(_)) => continue,
                Err(e) => {
                    log::warn!("custom music: {} stopped: {e}", self.path);
                    break;
                }
            };
            push_frames(&self.samples, channels, &mut block);
            if block.len() < target {
                continue;
            }
            let full = std::mem::replace(&mut block, Vec::with_capacity(target));
            if !send(full) {
                return;
            }
        }
        if !block.is_empty() {
            send(block);
        }
    }

    /// The next packet, or `None` at the end. A read error ends the file with a log line.
    fn next_packet(&mut self) -> Option<Packet> {
        match self.format.next_packet() {
            Ok(packet) => packet,
            Err(e) => {
                log::warn!("custom music: {} stopped early: {e}", self.path);
                None
            }
        }
    }
}

/// What the probe reads for `path` and the extension that tells it what that is. A file is opened as it is; an EA Audio
/// `.SPS` stream (the songs of NFS: Most Wanted 2012, Layer III in EA's frame packing) is read whole and repacked to
/// MPEG-1 Layer III in memory by `ea_audio::sps::to_mp3`, of which the first core (the front stereo pair) is played. The
/// file is never changed and nothing is written, so a song can be played from the 2012 install itself.
fn open_media(path: &Path, shown: &str) -> Result<(Box<dyn MediaSource>, String), String> {
    let extension = path.extension().and_then(|e| e.to_str()).unwrap_or_default().to_ascii_lowercase();
    if extension != "sps" {
        let file = File::open(path).map_err(|e| format!("{shown}: {e}"))?;
        let media: Box<dyn MediaSource> = Box::new(file);
        return Ok((media, extension));
    }
    let data = std::fs::read(path).map_err(|e| format!("{shown}: {e}"))?;
    let mp3 = ea_audio::sps::to_mp3(&data).map_err(|e| format!("{shown}: {e}"))?;
    let core = mp3.cores.into_iter().next().ok_or_else(|| format!("{shown}: the stream has no audio"))?;
    let media: Box<dyn MediaSource> = Box::new(Cursor::new(core.bytes));
    Ok((media, "mp3".to_owned()))
}

/// The first audio track: its id, its codec parameters and its length in frames when the container gives one.
fn audio_track(format: &dyn FormatReader) -> Option<(u32, AudioCodecParameters, Option<u64>)> {
    format.tracks().iter().find_map(|track| match &track.codec_params {
        Some(CodecParameters::Audio(params)) => Some((track.id, params.clone(), track.num_frames)),
        _ => None,
    })
}

/// The title, artist and album of the file's tags (the first of each kind that is not blank).
fn read_tags(format: &mut dyn FormatReader) -> Tags {
    let mut tags = Tags::default();
    let metadata = format.metadata();
    let Some(revision) = metadata.current() else { return tags };
    for tag in &revision.media.tags {
        let (slot, text) = match &tag.std {
            Some(StandardTag::TrackTitle(text)) => (&mut tags.title, text),
            Some(StandardTag::Artist(text)) => (&mut tags.artist, text),
            Some(StandardTag::Album(text)) => (&mut tags.album, text),
            _ => continue,
        };
        let text = text.trim();
        if slot.is_none() && !text.is_empty() {
            *slot = Some(text.to_owned());
        }
    }
    tags
}

/// Decode `packet` into `samples` (interleaved); returns the channel count of the decoded buffer.
fn decode_into(decoder: &mut dyn AudioDecoder, packet: &Packet, samples: &mut Vec<f32>) -> DecodeResult<usize> {
    let buffer = decoder.decode(packet)?;
    buffer.copy_to_vec_interleaved(samples);
    Ok(buffer.spec().channels().count())
}

/// Append stereo frames of interleaved `samples`: mono is duplicated, and of more channels the first two are kept.
fn push_frames(samples: &[f32], channels: usize, block: &mut Block) {
    let channels = channels.max(1);
    block.extend(samples.chunks_exact(channels).map(|frame| {
        let left = frame[0];
        Frame::new(left, frame.get(1).copied().unwrap_or(left))
    }));
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::radio::custom::test_files::{folder, write_wav};

    fn drain(path: &Path) -> usize {
        let (_, rate, _) = probe(path).unwrap();
        let mut frames = 0;
        stream(path, rate, |block| {
            frames += block.len();
            true
        })
        .unwrap();
        frames
    }

    #[test]
    fn a_mono_wav_opens_with_its_rate_and_length_and_every_frame_arrives() {
        let dir = folder("decode-mono");
        let path = write_wav(&dir, "mono", 8000, 1, 8000);
        let (tags, rate, seconds) = probe(&path).expect("a WAV opens");
        assert_eq!(rate, 8000);
        assert_eq!(tags, Tags::default());
        assert!((seconds.unwrap() - 1.0).abs() < 1e-3);
        assert_eq!(drain(&path), 8000);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_stereo_wav_keeps_both_channels_as_frames() {
        let dir = folder("decode-stereo");
        let path = write_wav(&dir, "stereo", 22050, 2, 5000);
        assert_eq!(drain(&path), 5000);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_file_that_is_not_audio_is_an_error_that_names_it() {
        let path = std::env::temp_dir().join(format!("nfsmw-custom-decode-{}-junk.wav", std::process::id()));
        std::fs::write(&path, b"this is not audio at all").unwrap();
        let err = probe(&path).expect_err("junk does not open");
        assert!(err.contains("junk.wav"), "{err}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn an_sps_file_that_is_not_a_stream_is_an_error_that_names_it() {
        let path = std::env::temp_dir().join(format!("nfsmw-custom-decode-{}-junk.sps", std::process::id()));
        std::fs::write(&path, b"this is not an EA audio stream").unwrap();
        let err = probe(&path).expect_err("junk does not open");
        assert!(err.contains("junk.sps"), "{err}");
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn a_missing_file_is_an_error() {
        let path = std::env::temp_dir().join("nfsmw-custom-decode-does-not-exist.mp3");
        assert!(probe(&path).is_err());
    }

    #[test]
    fn mono_is_duplicated_and_more_channels_keep_the_front_pair() {
        let mut block = Vec::new();
        push_frames(&[0.5, -0.5], 1, &mut block);
        push_frames(&[0.25, 0.5, 9.0, 9.0], 4, &mut block);
        assert_eq!(block, [Frame::new(0.5, 0.5), Frame::new(-0.5, -0.5), Frame::new(0.25, 0.5)]);
    }
}
