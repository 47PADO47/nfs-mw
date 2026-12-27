//! Windows Spatial Sound. The active system provider owns speaker or headphone
//! rendering. The application never switches providers or changes device settings.
#![allow(unsafe_code, reason = "Windows spatial audio COM and scoped object buffers")]

use super::multichannel::objects::{DYNAMIC, LIMIT, WIDTH};
use super::speaker_output::{Apartment, default_device};
use anyhow::{Result, ensure};
use std::mem::{ManuallyDrop, size_of};
use windows::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{StructuredStorage::*, *};
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::Variant::VT_BLOB;

const BED: [AudioObjectType; DYNAMIC] = [
    AudioObjectType_FrontLeft,
    AudioObjectType_FrontRight,
    AudioObjectType_FrontCenter,
    AudioObjectType_LowFrequency,
    AudioObjectType_BackLeft,
    AudioObjectType_BackRight,
    AudioObjectType_SideLeft,
    AudioObjectType_SideRight,
    AudioObjectType_TopFrontLeft,
    AudioObjectType_TopFrontRight,
    AudioObjectType_TopBackLeft,
    AudioObjectType_TopBackRight,
];

struct Event(HANDLE);
impl Drop for Event {
    fn drop(&mut self) {
        // SAFETY: this worker owns the event, and releases the stream first.
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub(super) struct Spatial {
    bed: Vec<ISpatialAudioObject>,
    moving: Vec<ISpatialAudioObject>,
    stream: ISpatialAudioObjectRenderStream,
    event: Event,
    devices: IMMDeviceEnumerator,
    id: Vec<u16>,
    samples: Vec<f32>,
    width: usize,
    limit: usize,
    _apartment: Apartment,
}

impl Spatial {
    pub fn open() -> Result<Self> {
        // SAFETY: all interfaces and the event belong to this COM apartment.
        // Object format and activation data live through the synchronous call.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok()?;
            let apartment = Apartment;
            let devices = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let (device, id) = default_device(&devices)?;
            let client: ISpatialAudioClient = device.Activate(CLSCTX_ALL, None)?;
            let limit = client.GetMaxDynamicObjectCount()?.min(LIMIT as u32);
            ensure!(limit != 0, "Windows spatial sound is unavailable");
            let mask = client.GetNativeStaticObjectTypeMask()?.0;
            let mut width = BED.iter().take_while(|speaker| mask & speaker.0 != 0).count();
            ensure!(width >= 8, "missing spatial bed channels");
            if width < DYNAMIC {
                width = 8;
            }
            let speakers = BED[..width].iter().fold(0, |mask, s| mask | s.0);
            let mono = WAVEFORMATEX {
                wFormatTag: 3,
                nChannels: 1,
                nSamplesPerSec: 48000,
                nAvgBytesPerSec: 192000,
                nBlockAlign: 4,
                wBitsPerSample: 32,
                cbSize: 0,
            };
            client.IsAudioObjectFormatSupported(&mono)?;
            let frames = client.GetMaxFrameCount(&mono)? as usize;
            ensure!((1..=48000).contains(&frames), "invalid spatial frame count");
            let event = Event(CreateEventW(None, false, false, None)?);
            let mut params = SpatialAudioObjectRenderStreamActivationParams {
                ObjectFormat: &mono,
                StaticObjectTypeMask: AudioObjectType(speakers),
                MinDynamicObjectCount: 0,
                MaxDynamicObjectCount: limit,
                Category: AudioCategory_GameEffects,
                EventHandle: event.0,
                NotifyObject: ManuallyDrop::new(None),
            };
            // VT_BLOB borrows stack data. Do not PropVariantClear this borrowed view.
            let blob = BLOB {
                cbSize: size_of::<SpatialAudioObjectRenderStreamActivationParams>() as u32,
                pBlobData: std::ptr::from_mut(&mut params).cast(),
            };
            let variant = ManuallyDrop::new(PROPVARIANT {
                Anonymous: PROPVARIANT_0 {
                    Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                        vt: VT_BLOB,
                        Anonymous: PROPVARIANT_0_0_0 { blob },
                        ..Default::default()
                    }),
                },
            });
            let stream: ISpatialAudioObjectRenderStream = client.ActivateSpatialAudioStream(&*variant)?;
            stream.Start()?;
            Ok(Self {
                bed: Vec::with_capacity(width),
                moving: Vec::with_capacity(LIMIT),
                stream,
                event,
                devices,
                id,
                samples: vec![0.; frames * WIDTH],
                width,
                limit: limit as usize,
                _apartment: apartment,
            })
        }
    }

    pub fn speakers(&self) -> usize {
        self.width
    }
    pub fn still_default(&self) -> Result<bool> {
        Ok(default_device(&self.devices)?.1 == self.id)
    }

    /// The callback writes interleaved samples, including one lane per live
    /// dynamic object, and returns their listener-relative positions.
    pub fn update(
        &mut self,
        wanted: usize,
        render: impl FnOnce(&mut [f32], usize, bool) -> [[f32; 3]; LIMIT],
    ) -> Result<()> {
        let (mut available, mut frames) = (0, 0);
        // SAFETY: event and stream remain live. Always end an update even if a
        // buffer is rejected or the endpoint is invalidated during the pass.
        unsafe {
            ensure!(WaitForSingleObject(self.event.0, 250) == WAIT_OBJECT_0, "spatial clock stalled");
            self.stream.BeginUpdatingAudioObjects(&mut available, &mut frames)?;
            let result = self.fill(frames as usize, available as usize, wanted.min(self.limit), render);
            self.stream.EndUpdatingAudioObjects()?;
            result
        }
    }

    fn fill(
        &mut self,
        frames: usize,
        available: usize,
        wanted: usize,
        render: impl FnOnce(&mut [f32], usize, bool) -> [[f32; 3]; LIMIT],
    ) -> Result<()> {
        if frames == 0 {
            return Ok(());
        }
        ensure!(frames <= self.samples.len() / WIDTH, "unexpected spatial frame count");
        // SAFETY: called only inside a successful Begin/End pair. Buffer
        // pointers stay local and are used only before EndUpdatingAudioObjects.
        unsafe {
            while self.bed.len() < self.width {
                self.bed.push(self.stream.ActivateSpatialAudioObject(BED[self.bed.len()])?);
            }
            self.moving.retain(|voice| voice.IsActive().is_ok_and(|active| active.as_bool()));
            for voice in self.moving.drain(wanted.min(self.moving.len())..) {
                let _ = voice.SetEndOfStream(0);
            }
            for _ in 0..available.min(wanted.saturating_sub(self.moving.len())) {
                let Ok(voice) = self.stream.ActivateSpatialAudioObject(AudioObjectType_Dynamic) else { break };
                self.moving.push(voice);
            }
            let mut buffers = [std::ptr::null_mut(); WIDTH];
            for (voice, dst) in self.bed.iter().zip(&mut buffers) {
                *dst = buffer(voice, frames)?;
            }
            let mut count = 0;
            self.moving.retain(|voice| {
                let Ok(pointer) = buffer(voice, frames) else {
                    return false;
                };
                buffers[DYNAMIC + count] = pointer;
                count += 1;
                true
            });
            let samples = &mut self.samples[..frames * WIDTH];
            let positions = render(samples, count, self.width == DYNAMIC);
            for (i, voice) in self.moving.iter().enumerate() {
                let [x, y, z] = positions[i];
                if voice.SetPosition(x, y, z).is_err() {
                    super::multichannel::fold_object(samples, i, [x, y, z]);
                }
            }
            for (channel, dst) in buffers.into_iter().enumerate() {
                if dst.is_null() {
                    continue;
                }
                for (i, frame) in samples.as_chunks::<WIDTH>().0.iter().enumerate() {
                    dst.add(i).write_unaligned(frame[channel]);
                }
            }
        }
        Ok(())
    }
}

fn buffer(voice: &ISpatialAudioObject, frames: usize) -> Result<*mut f32> {
    let (mut data, mut bytes) = (std::ptr::null_mut(), 0);
    // SAFETY: this object was activated on the current render stream.
    unsafe {
        voice.GetBuffer(&mut data, &mut bytes)?;
    }
    ensure!(!data.is_null() && bytes as usize == frames * size_of::<f32>(), "invalid object buffer");
    Ok(data.cast())
}

impl Drop for Spatial {
    fn drop(&mut self) {
        // SAFETY: stream is live and Stop is paired with Start on this thread.
        unsafe {
            let _ = self.stream.Stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    #[ignore = "requires an enabled Windows spatial sound provider, outputs only zeros"]
    fn silent_spatial_device_open() -> Result<()> {
        let mut output = Spatial::open()?;
        for _ in 0..5 {
            output.update(2, |frames, count, height| {
                println!("silent spatial update: {} frames, {count} objects, height={height}", frames.len() / WIDTH);
                frames.fill(0.);
                [[0., 0., -1.]; LIMIT]
            })?;
        }
        Ok(())
    }
}
