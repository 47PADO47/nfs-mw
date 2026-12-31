//! A single copy of the composed display image. Only the copy is submitted on the render thread.
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use blackbox_gfx::{RgbaImage, capture::FrameReadback};
use wgpu::TextureFormat;

use super::{RenderError, Renderer, is_bgra, pack_rgba};

mod hdr;

const TIMEOUT: Duration = Duration::from_secs(10);
pub(in crate::gpu) type Request = Sender<Result<Staged, RenderError>>;

pub(in crate::gpu) struct Staged {
    device: wgpu::Device,
    buffer: wgpu::Buffer,
    row: u32,
    size: (u32, u32),
    format: TextureFormat,
    white: f32,
}

impl Renderer {
    pub(in crate::gpu) fn request_output(&mut self) -> Result<FrameReadback, RenderError> {
        if self.captures.output.is_some() {
            return Err(RenderError::Device("frame copy already requested".into()));
        }
        let (send, receive) = mpsc::channel();
        self.captures.output = Some(send);
        Ok(Box::new(move || {
            receive.recv_timeout(TIMEOUT).map_err(|e| RenderError::Device(format!("frame unavailable: {e}")))??.read()
        }))
    }

    pub(in crate::gpu) fn stage_output(&self, image: &wgpu::Texture) -> Result<Staged, RenderError> {
        if !image.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return Err(RenderError::Device("surface cannot be copied".into()));
        }
        let format = image.format();
        let stride = match format {
            TextureFormat::Bgra8Unorm
            | TextureFormat::Bgra8UnormSrgb
            | TextureFormat::Rgba8Unorm
            | TextureFormat::Rgba8UnormSrgb
            | TextureFormat::Rgb10a2Unorm => 4,
            TextureFormat::Rgba16Float => 8,
            _ => return Err(RenderError::Device(format!("unsupported display format {format:?}"))),
        };
        let size = (image.width(), image.height());
        let (buffer, row) = self.copy_to_readback(image, size, stride);
        let white = self.display_status().scene_white_nits;
        Ok(Staged { device: self.device.clone(), buffer, row, size, format, white })
    }
}

impl Staged {
    fn read(self) -> Result<RgbaImage, RenderError> {
        let slice = self.buffer.slice(..);
        let (send, receive) = mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |result| {
            let _ = send.send(result);
        });
        // Never hold the device waiting for the GPU. Further submits can also retire the copy.
        let start = Instant::now();
        loop {
            self.device.poll(wgpu::PollType::Poll).map_err(|e| RenderError::Device(e.to_string()))?;
            match receive.recv_timeout(Duration::from_millis(2)) {
                Ok(Ok(())) => break,
                Err(mpsc::RecvTimeoutError::Timeout) if start.elapsed() < TIMEOUT => continue,
                result => return Err(RenderError::Device(format!("frame mapping failed: {result:?}"))),
            }
        }
        let bytes = slice.get_mapped_range().map_err(|e| RenderError::Device(format!("frame readback: {e:?}")))?;
        let (width, height) = self.size;
        let rgba = match self.format {
            TextureFormat::Rgba16Float | TextureFormat::Rgb10a2Unorm => {
                hdr::sdr(&bytes, self.row, self.size, self.format, self.white)
            }
            format => pack_rgba(&bytes, self.row, width, height, is_bgra(format)),
        };
        RgbaImage::new(width, height, rgba)
    }
}
