//! What "Auto" stands for in the upscaler and in its quality (docs/upscaling.md). The upscaler goes by what the renderer
//! can run, the quality by the size of the picture, so both follow a new graphics card, monitor or window.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};

use blackbox_gfx::{Capabilities, GraphicsSettings, UpscaleQuality as Mode};
use nfsmw_config::settings::advanced::TOOK;

use super::{Settings, UpscaleMode, UpscaleQuality};

/// How the settings file says [`UpscaleQuality::Auto`]. The word `auto` in a file is from before it went by the picture:
/// it was another name for quality, and stays that.
const IN_FILE: &str = "by-resolution";
/// The size of the picture on the screen now, for the menus. Zero until there is one.
static OUTPUT: AtomicU64 = AtomicU64::new(0);

/// The quality in a settings file.
pub(super) fn quality_in_file(text: &str) -> Result<UpscaleQuality, String> {
    match text {
        "auto" => Ok(UpscaleQuality::Quality),
        IN_FILE => Ok(UpscaleQuality::Auto),
        text => text.parse(),
    }
}

/// The quality as a settings file says it.
pub(super) fn quality_to_file(quality: UpscaleQuality) -> String {
    if quality == UpscaleQuality::Auto { IN_FILE.to_owned() } else { quality.to_string() }
}

/// Fill in the quality of a request that leaves it to the size of the picture. A minimised window has none and keeps the
/// one of `before`.
pub fn settle(request: &mut GraphicsSettings, output: [u32; 2], before: Option<&GraphicsSettings>) {
    let is_there = output[0] > 0 && output[1] > 0;
    if is_there {
        OUTPUT.store(u64::from(output[0]) << 32 | u64::from(output[1]), Ordering::Relaxed);
    }
    if request.upscale_quality == Mode::Auto {
        request.upscale_quality = match before {
            Some(before) if !is_there => before.upscale_quality,
            _ => Mode::for_output(output),
        };
    }
}

/// The size of the picture now, once there is one.
pub fn output() -> Option<[u32; 2]> {
    let size = OUTPUT.load(Ordering::Relaxed);
    (size > 0).then_some([(size >> 32) as u32, size as u32])
}

impl UpscaleQuality {
    /// The quality for a picture of this size: itself, unless it is Auto.
    pub fn at(self, output: [u32; 2]) -> Self {
        let picked = Mode::for_output(output);
        match self {
            Self::Auto => Self::ALL.into_iter().find(|quality| quality.mode() == picked).unwrap_or_default(),
            own => own,
        }
    }
}

impl Settings {
    /// These settings with the upscaler that Auto takes on this renderer. Another choice stays, even one the renderer
    /// cannot run.
    pub fn with_upscaler(&self, caps: &Capabilities) -> Settings {
        match self.upscaler {
            UpscaleMode::Auto => Settings { upscaler: self.effective(caps).upscaler, ..*self },
            _ => *self,
        }
    }
}

/// Tell the launcher what Auto took: it cannot know that by itself. `told` is what it was told before.
pub fn tell(running: &GraphicsSettings, config: &Path, told: &mut Option<String>) {
    let text = format!(
        "upscaler = \"{}\"\nupscale_quality = \"{}\"\n",
        running.upscaler.name(),
        running.upscale_quality.name()
    );
    if told.as_ref() == Some(&text) {
        return;
    }
    let path = config.with_file_name(TOOK);
    if let Err(error) = std::fs::write(&path, &text) {
        log::debug!("the launcher cannot show what Auto took: {}: {error}", path.display());
    }
    *told = Some(text);
}

#[cfg(test)]
mod tests {
    use blackbox_gfx::{Upscaler, resolve};

    use super::*;
    use crate::settings::{Partial, file, test_caps, write};

    fn auto() -> Settings {
        let both = (Some(UpscaleMode::Auto), Some(UpscaleQuality::Auto));
        Partial { upscaler: both.0, upscale_quality: both.1, ..Partial::default() }.into()
    }

    #[test]
    fn auto_takes_the_best_smart_upscaler_and_never_fsr_1() {
        let taken = |remove: &[Upscaler]| {
            let mut caps = test_caps::full();
            remove.iter().for_each(|upscaler| caps.upscalers.remove(*upscaler));
            auto().with_upscaler(&caps).upscaler
        };
        assert_eq!(taken(&[]), UpscaleMode::Dlss);
        assert_eq!(taken(&[Upscaler::Dlss]), UpscaleMode::Fsr4);
        assert_eq!(taken(&[Upscaler::Dlss, Upscaler::Fsr4]), UpscaleMode::Fsr3);
        assert_eq!(taken(&[Upscaler::Dlss, Upscaler::Fsr4, Upscaler::Fsr3]), UpscaleMode::Off);
        let own = Settings { upscaler: UpscaleMode::Dlss, ..auto() };
        assert_eq!(own.with_upscaler(&test_caps::native()).upscaler, UpscaleMode::Dlss, "a choice stays");
    }

    #[test]
    fn the_quality_follows_the_size_of_the_picture() {
        let mut before = None;
        for (output, scale) in [
            ([3840, 2160], 1.0 / 1.7),
            ([2560, 1440], 1.0 / 1.5),
            ([1920, 1080], 1.0),
            ([0, 0], 1.0),
            ([3840, 2160], 1.0 / 1.7),
        ] {
            let mut request = auto().graphics();
            settle(&mut request, output, before.as_ref());
            let run = resolve(&request, &test_caps::full()).effective;
            assert!((run.render_scale - scale).abs() < 1e-4, "{output:?}: {}", run.render_scale);
            before = Some(request);
        }
        let mut own = Settings { upscale_quality: UpscaleQuality::Performance, ..auto() }.graphics();
        settle(&mut own, [1920, 1080], None);
        assert_eq!(own.upscale_quality, Mode::Performance);
        assert_eq!(UpscaleQuality::Auto.at([3840, 2160]), UpscaleQuality::Balanced);
    }

    #[test]
    fn auto_in_an_older_file_stays_quality_and_the_new_one_is_kept() {
        let read = |text: &str| file::parse(text, "test").upscale_quality;
        assert_eq!(read("upscale_quality = 'auto'"), Some(UpscaleQuality::Quality));
        let saved = write::merge("upscale_quality = 'auto'", &auto().graphics_layer()).unwrap();
        assert_eq!(read(&saved), Some(UpscaleQuality::Auto), "{saved}");
        assert_eq!(file::parse(&saved, "test").upscaler, Some(UpscaleMode::Auto));
    }

    #[test]
    fn the_launcher_is_told_once_per_change() {
        let folder = std::env::temp_dir().join(format!("nfsmw-auto-upscaling-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let (config, mut told) = (folder.join("config.toml"), None);
        let mut run = resolve(&auto().graphics(), &test_caps::full()).effective;
        settle(&mut run, [3840, 2160], None);
        tell(&run, &config, &mut told);
        let text = std::fs::read_to_string(folder.join(TOOK)).unwrap();
        assert_eq!(text, "upscaler = \"dlss\"\nupscale_quality = \"balanced\"\n");
        std::fs::remove_dir_all(&folder).unwrap();
        tell(&run, &config, &mut told);
        assert!(!folder.exists());
    }
}
