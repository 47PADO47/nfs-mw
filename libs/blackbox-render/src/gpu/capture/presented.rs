//! Opt-in diagnostics for tools/flicker.py. Read the actual SDR output after the UI and temporal
//! passes. A screenshot redraw would use different history, ray counts and antialiasing.
use super::{FrameParams, Renderer};
use std::fs::{self, File};
use std::io::Write;
use std::path::PathBuf;
use std::sync::Mutex;

struct Sequence {
    directory: PathBuf,
    index: u32,
    count: u32,
    log: File,
}

// The console and renderer may run on different threads. Only the main output calls save_presented.
static RECORDING: Mutex<Option<Sequence>> = Mutex::new(None);

fn valid_label(label: &str) -> bool {
    !label.is_empty() && label.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-'))
}

impl Renderer {
    /// Record the next few presented frames from a single native renderer. The caller must set
    /// BLACKBOX_FRAME_DIR to an existing output directory. Never overwrite an earlier run.
    pub fn record_frames(label: &str, count: u32) -> Result<(), String> {
        if !valid_label(label) || !(3..=240).contains(&count) {
            return Err("expected a simple label and 3 to 240 frames".into());
        }
        let root = std::env::var_os("BLACKBOX_FRAME_DIR").ok_or("set BLACKBOX_FRAME_DIR first")?;
        let directory = PathBuf::from(root).join(label);
        let mut slot = RECORDING.lock().unwrap();
        if slot.is_some() {
            return Err("a recording is already in progress".into());
        }
        fs::create_dir(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
        let mut log = File::create_new(directory.join("frames.txt")).map_err(|e| e.to_string())?;
        writeln!(log, "{count}").map_err(|e| e.to_string())?;
        *slot = Some(Sequence { directory, index: 0, count, log });
        Ok(())
    }

    pub(in crate::gpu) fn save_presented(&self, image: &wgpu::Texture, frame: &FrameParams, reuse: bool) {
        let mut slot = RECORDING.lock().unwrap();
        let Some(seq) = slot.as_mut() else { return };
        if let Err(error) = seq.save(self, image, frame, reuse) {
            log::error!("stopping frame recording: {error}");
            *slot = None;
            return;
        }
        if seq.index == seq.count {
            *slot = None;
        }
    }
}

impl Sequence {
    fn save(
        &mut self,
        renderer: &Renderer,
        image: &wgpu::Texture,
        frame: &FrameParams,
        reuse: bool,
    ) -> Result<(), Box<dyn std::error::Error>> {
        if !image.usage().contains(wgpu::TextureUsages::COPY_SRC) {
            return Err("output cannot be copied, use an offscreen SDR run".into());
        }
        let (w, h) = (image.width(), image.height());
        let rgba = renderer.read_texture_bytes(image, (w, h))?;
        let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
        for pixel in rgba.as_chunks::<4>().0 {
            rgb.extend_from_slice(&pixel[..3]);
        }
        let mut file = File::create_new(self.directory.join(format!("{:04}.ppm", self.index)))?;
        write!(file, "P6\n{w} {h}\n255\n")?;
        file.write_all(&rgb)?;
        writeln!(self.log, "{} {reuse} {:?}", self.index, frame.view_proj().to_cols_array())?;
        self.index += 1;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn recording_stays_in_one_new_subdirectory() {
        for label in ["", "..", "a/b", r"a\b", "a:b"] {
            assert!(!super::valid_label(label));
        }
        assert!(super::valid_label("street-2_on"));
    }
}
