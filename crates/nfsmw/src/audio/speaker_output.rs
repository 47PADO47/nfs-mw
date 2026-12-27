//! A shared Windows speaker stream. Own all COM objects on the calling worker.
//! The caller supplies interleaved floats in the endpoint's native order.
#![allow(unsafe_code, reason = "WASAPI COM methods and borrowed audio buffers")]

use anyhow::{Result, ensure};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::*;
use windows::core::GUID;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Format {
    pub channels: usize,
    pub rate: u32,
}

fn supported(channels: u16, mask: u32, kind: EndpointFormFactor, physical: Option<u32>) -> bool {
    if ![Speakers, DigitalAudioDisplayDevice, LineLevel].contains(&kind) {
        return false;
    }
    // Some HDMI drivers omit the physical mask. The shared mix format still reflects
    // the Windows speaker setup. An explicit two-speaker configuration takes priority.
    matches!((channels, mask), (6, 0x3f | 0x60f) | (8, 0x63f)) && physical.is_none_or(|p| p & mask == mask)
}

fn default_device(devices: &IMMDeviceEnumerator) -> Result<(IMMDevice, Vec<u16>)> {
    // SAFETY: the enumerator is live in this apartment. Copy and free the returned task allocation.
    unsafe {
        let device = devices.GetDefaultAudioEndpoint(eRender, eConsole)?;
        let name = device.GetId()?;
        let id = name.as_wide().to_vec();
        CoTaskMemFree(Some(name.as_ptr().cast()));
        Ok((device, id))
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: paired with the successful initialization on this worker.
        unsafe { CoUninitialize() };
    }
}

pub(super) struct Stream {
    render: IAudioRenderClient,
    client: IAudioClient,
    devices: IMMDeviceEnumerator,
    id: Vec<u16>,
    format: Format,
    frames: u32,
    _apartment: Apartment,
}

impl Stream {
    pub fn open() -> Result<Option<Self>> {
        // SAFETY: the worker owns the apartment and releases all interfaces before it closes.
        let (apartment, devices, device, id, client, mix) = unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let apartment = Apartment;
            let devices = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let (device, id) = default_device(&devices)?;
            let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let raw = client.GetMixFormat()?;
            // Only read the extension when the driver reports the full structure.
            let mix = ((*raw).wFormatTag == 0xfffe && (*raw).cbSize >= 22)
                .then(|| raw.cast::<WAVEFORMATEXTENSIBLE>().read_unaligned());
            CoTaskMemFree(Some(raw.cast()));
            (apartment, devices, device, id, client, mix)
        };
        let Some(mix) = mix else { return Ok(None) };
        let channels = mix.Format.nChannels;
        let rate = mix.Format.nSamplesPerSec;
        let subtype = mix.SubFormat;
        const FLOAT: GUID = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
        if !matches!(channels, 6 | 8)
            || !(44100..=192000).contains(&rate)
            || subtype != FLOAT
            || mix.Format.wBitsPerSample != 32
            || mix.Format.nBlockAlign != channels * 4
        {
            return Ok(None);
        }
        // SAFETY: these are read-only SDK properties. Initialize copies the validated
        // native format during the call. This stream shares the endpoint with the game.
        let (render, frames) = unsafe {
            let props = device.OpenPropertyStore(STGM_READ)?;
            let kind = EndpointFormFactor(u32::try_from(&props.GetValue(&PKEY_AudioEndpoint_FormFactor)?)? as i32);
            let speakers = props.GetValue(&PKEY_AudioEndpoint_PhysicalSpeakers)?;
            let physical = (!speakers.is_empty()).then(|| u32::try_from(&speakers)).transpose()?;
            if !supported(channels, mix.dwChannelMask, kind, physical) {
                return Ok(None);
            }
            client.Initialize(AUDCLNT_SHAREMODE_SHARED, 0, 400_000, 0, &mix.Format, None)?;
            (client.GetService()?, client.GetBufferSize()?)
        };
        let format = Format { channels: channels.into(), rate };
        Ok(Some(Self { render, client, devices, id, format, frames, _apartment: apartment }))
    }

    pub fn format(&self) -> Format {
        self.format
    }

    pub fn still_default(&self) -> Result<bool> {
        Ok(default_device(&self.devices)?.1 == self.id)
    }

    pub fn start(&self) -> Result<()> {
        // SAFETY: the caller has primed this initialized shared stream.
        unsafe { self.client.Start()? };
        Ok(())
    }

    /// The frame count already queued and the frame count available for writing.
    pub fn space(&self) -> Result<(u32, u32)> {
        // SAFETY: only this thread owns the initialized client.
        let queued = unsafe { self.client.GetCurrentPadding()? };
        ensure!(queued <= self.frames, "invalid speaker padding");
        Ok((queued, self.frames - queued))
    }

    pub fn submit(&mut self, data: &[f32]) -> Result<()> {
        let frames = data.len() / self.format.channels;
        ensure!(frames > 0 && frames <= self.frames as usize && data.len().is_multiple_of(self.format.channels));
        // SAFETY: GetBuffer grants exclusive write access for this many complete float
        // frames until ReleaseBuffer. The source is a distinct, fully initialized slice.
        unsafe {
            let dst = self.render.GetBuffer(frames as u32)?;
            std::ptr::copy_nonoverlapping(data.as_ptr().cast::<u8>(), dst, std::mem::size_of_val(data));
            self.render.ReleaseBuffer(frames as u32, 0)?;
        }
        Ok(())
    }
}

impl Drop for Stream {
    fn drop(&mut self) {
        // SAFETY: Stop is valid even if startup failed. All handles are still live.
        unsafe {
            let _ = self.client.Stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn surround_requires_a_matching_windows_speaker_configuration() {
        for (n, mask) in [(6, 0x3f), (6, 0x60f), (8, 0x63f)] {
            assert!(supported(n, mask, Speakers, Some(mask)));
            assert!(supported(n, mask, DigitalAudioDisplayDevice, None));
            assert!(!supported(n, mask, DigitalAudioDisplayDevice, Some(3)));
            assert!(!supported(n, mask, Headphones, None));
            assert!(!supported(n, mask, Headset, Some(mask)));
        }
        assert!(!supported(2, 3, Speakers, None));
        assert!(!supported(8, 0xff, Speakers, None));
        assert!(!supported(6, 0x63f, Speakers, None));
    }

    #[test]
    #[ignore = "opens a configured surround endpoint once and submits only zeros"]
    fn silent_speaker_device_open() -> Result<()> {
        let mut stream = Stream::open()?.ok_or_else(|| anyhow::anyhow!("no compatible speaker output"))?;
        let (_, frames) = stream.space()?;
        stream.submit(&vec![0.0; frames as usize * stream.format.channels])?;
        stream.start()?;
        std::thread::sleep(std::time::Duration::from_millis(25));
        assert!(stream.still_default()?);
        assert!(stream.space()?.0 < frames);
        println!("silent shared output {:?}, {frames} frames", stream.format);
        Ok(())
    }
}
