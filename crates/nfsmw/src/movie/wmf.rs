//! Synchronous Media Foundation source reader, confined to a dedicated decoder thread.
//! Resolve optional APIs at run time so Windows editions without Media Foundation can start.
#![allow(unsafe_code, reason = "Windows COM and dynamically loaded Media Foundation APIs")]

use std::ffi::c_void;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::ptr;

use anyhow::{Context, Result, ensure};
use blackbox_movie::YuvFrame;
use libloading::os::windows::{LOAD_LIBRARY_SEARCH_SYSTEM32, Library};
use windows::Win32::Media::MediaFoundation::*;
use windows::Win32::System::Com::{COINIT_MULTITHREADED, CoInitializeEx, CoUninitialize};
use windows::core::{HRESULT, Interface, PCWSTR};

const VIDEO: u32 = MF_SOURCE_READER_FIRST_VIDEO_STREAM.0 as u32;
const AUDIO: u32 = MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;

type Startup = unsafe extern "system" fn(u32, u32) -> HRESULT;
type Shutdown = unsafe extern "system" fn() -> HRESULT;
type CreateType = unsafe extern "system" fn(*mut *mut c_void) -> HRESULT;
type CreateReader = unsafe extern "system" fn(PCWSTR, *mut c_void, *mut *mut c_void) -> HRESULT;

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: balances the successful CoInitializeEx on this same thread.
        unsafe { CoUninitialize() };
    }
}

struct Runtime(Shutdown);
impl Drop for Runtime {
    fn drop(&mut self) {
        // SAFETY: the module outlives this guard, and all reader objects have been released.
        unsafe {
            let _ = (self.0)();
        }
    }
}

pub(super) fn read(path: &Path, size: [u32; 2], mut send: impl FnMut(i64, YuvFrame) -> bool) -> Result<()> {
    samples(path, VIDEO, |r| check_format(r, size), |time, sample| Ok(send(time, unpack(sample, size)?)))
}

pub(super) fn audio(path: &Path, mut send: impl FnMut(Vec<[i16; 6]>) -> bool) -> Result<()> {
    let mut frames = 0i64;
    samples(path, AUDIO, check_audio, |time, sample| {
        // WMA timestamps have millisecond precision. Do not drift across a discontinuity.
        ensure!((time - frames * 10_000_000 / 44_100).abs() < 200_000, "discontinuous soundtrack");
        let locked = lock(sample)?;
        let bytes = locked.bytes();
        ensure!(!bytes.is_empty() && bytes.len().is_multiple_of(12), "incomplete audio frame");
        let pcm: Vec<_> = bytes
            .as_chunks::<12>()
            .0
            .iter()
            .map(|frame| std::array::from_fn(|i| i16::from_le_bytes([frame[2 * i], frame[2 * i + 1]])))
            .collect();
        frames += pcm.len() as i64;
        Ok(send(pcm))
    })
}

fn check_audio(reader: &IMFSourceReader) -> Result<()> {
    // SAFETY: reader belongs to this worker. All attributes use Windows SDK identifiers.
    unsafe {
        let media = reader.GetCurrentMediaType(AUDIO)?;
        ensure!(
            media.GetGUID(&MF_MT_SUBTYPE)? == MFAudioFormat_PCM
                && media.GetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE)? == 16
                && media.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND)? == 44_100
                && media.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS)? == 6
                && media.GetUINT32(&MF_MT_AUDIO_CHANNEL_MASK)? == 0x3f,
            "unexpected movie surround layout"
        );
    }
    Ok(())
}

fn samples(
    path: &Path,
    stream: u32,
    check: impl Fn(&IMFSourceReader) -> Result<()>,
    mut visit: impl FnMut(i64, &IMFSample) -> Result<bool>,
) -> Result<()> {
    // The overlay index canonicalizes paths. The source reader treats a verbatim
    // drive prefix as a network name and returns ERROR_BAD_NETPATH.
    let mut name: Vec<u16> = path.as_os_str().encode_wide().chain([0]).collect();
    if let Some(std::path::Component::Prefix(prefix)) = path.components().next() {
        match prefix.kind() {
            std::path::Prefix::VerbatimDisk(_) => {
                name.drain(..4);
            }
            std::path::Prefix::VerbatimUNC(..) => {
                name.drain(2..8);
            }
            _ => {}
        }
    }
    // SAFETY: we load only OS modules, resolving the four exports with their Windows SDK
    // signatures. Both libraries live longer than the COM objects and startup guard.
    let (platform, source) = unsafe {
        (
            Library::load_with_flags("mfplat.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)?,
            Library::load_with_flags("mfreadwrite.dll", LOAD_LIBRARY_SEARCH_SYSTEM32)?,
        )
    };
    // SAFETY: the worker owns its COM apartment. All out pointers refer to live local
    // variables. Successful factory calls transfer one owned reference to each wrapper.
    let (_apartment, _runtime, reader) = unsafe {
        let start = platform.get::<Startup>(b"MFStartup")?;
        let stop = platform.get::<Shutdown>(b"MFShutdown")?;
        let create_type = platform.get::<CreateType>(b"MFCreateMediaType")?;
        let create_reader = source.get::<CreateReader>(b"MFCreateSourceReaderFromURL")?;
        CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
        let apartment = Apartment;
        start(MF_VERSION, MFSTARTUP_FULL).ok()?;
        let runtime = Runtime(*stop);
        let mut raw = ptr::null_mut();
        create_reader(PCWSTR(name.as_ptr()), ptr::null_mut(), &mut raw).ok()?;
        ensure!(!raw.is_null(), "no Windows media reader");
        let reader = IMFSourceReader::from_raw(raw);
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32, false)?;
        reader.SetStreamSelection(stream, true)?;
        let mut raw = ptr::null_mut();
        create_type(&mut raw).ok()?;
        ensure!(!raw.is_null(), "no media type");
        let media = IMFMediaType::from_raw(raw);
        let (major, sub) = if stream == VIDEO {
            (MFMediaType_Video, MFVideoFormat_NV12)
        } else {
            (MFMediaType_Audio, MFAudioFormat_PCM)
        };
        media.SetGUID(&MF_MT_MAJOR_TYPE, &major)?;
        media.SetGUID(&MF_MT_SUBTYPE, &sub)?;
        reader.SetCurrentMediaType(stream, None, &media)?;
        (apartment, runtime, reader)
    };
    check(&reader)?;
    loop {
        let (mut flags, mut time, mut sample) = (0, 0, None);
        // SAFETY: synchronous reader, valid output slots, no callbacks or shared pointers.
        unsafe { reader.ReadSample(stream, 0, None, Some(&mut flags), Some(&mut time), Some(&mut sample))? };
        ensure!(flags & MF_SOURCE_READERF_ERROR.0 as u32 == 0, "Media Foundation read error");
        if flags & MF_SOURCE_READERF_CURRENTMEDIATYPECHANGED.0 as u32 != 0 {
            check(&reader)?;
        }
        if let Some(sample) = sample
            && !visit(time, &sample)?
        {
            return Ok(());
        }
        if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 {
            return Ok(());
        }
    }
}

fn check_format(reader: &IMFSourceReader, [width, height]: [u32; 2]) -> Result<()> {
    // SAFETY: a live reader on its owning thread, with SDK attribute identifiers.
    unsafe {
        let current = reader.GetCurrentMediaType(VIDEO)?;
        ensure!(current.GetGUID(&MF_MT_SUBTYPE)? == MFVideoFormat_NV12, "unexpected video format");
        let shape = current.GetUINT64(&MF_MT_FRAME_SIZE)?;
        ensure!(shape == (u64::from(width) << 32 | u64::from(height)), "unexpected video dimensions");
        ensure!(current.GetUINT32(&MF_MT_DEFAULT_STRIDE).unwrap_or(width) == width, "padded video rows");
    }
    Ok(())
}

struct Locked {
    buffer: IMFMediaBuffer,
    data: *mut u8,
    len: usize,
}

impl Locked {
    fn bytes(&self) -> &[u8] {
        // SAFETY: the lock guarantees this range is readable until drop. The slice borrows the guard.
        unsafe { std::slice::from_raw_parts(self.data, self.len) }
    }
}
impl Drop for Locked {
    fn drop(&mut self) {
        // SAFETY: only constructed after Lock succeeded. The borrowed pixels are no longer used.
        unsafe {
            let _ = self.buffer.Unlock();
        }
    }
}

fn lock(sample: &IMFSample) -> Result<Locked> {
    let (mut raw, mut len) = (ptr::null_mut(), 0);
    // SAFETY: the sample is local and stays live. Lock writes to the two output variables.
    let locked = unsafe {
        let buffer = sample.ConvertToContiguousBuffer()?;
        buffer.Lock(&mut raw, None, Some(&mut len))?;
        Locked { buffer, data: raw, len: len as usize }
    };
    ensure!(!raw.is_null(), "missing sample data");
    Ok(locked)
}

fn unpack(sample: &IMFSample, [w, h]: [u32; 2]) -> Result<YuvFrame> {
    let locked = lock(sample)?;
    let bytes = locked.bytes();
    let (width, height) = (w as usize, h as usize);
    let count = width * height;
    ensure!(bytes.len() == count + count / 2, "invalid NV12 buffer size {}", bytes.len());
    let (luma, chroma) = bytes.split_at_checked(count).context("short video sample")?;
    let (u, v) = chroma.as_chunks::<2>().0.iter().map(|&[u, v]| (u, v)).unzip();
    Ok(YuvFrame { width, height, y: luma.to_vec(), u, v })
}
