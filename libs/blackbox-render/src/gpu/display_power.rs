//! Whether the display is switched off, as the system does after a while without input.
//!
//! The presentation engine can then hand out window images very slowly, half a second and more apiece. So the renderer
//! asks for none until the display is back and draws its frames into a spare image (`spare_output.rs`). A slow image at
//! any other time, such as when a remote desktop session takes the display, only costs the frame: `vendor/README.md`.

#[cfg(windows)]
#[path = "display_power/windows.rs"]
mod system;

#[cfg(not(windows))]
mod system {
    pub(crate) fn asleep() -> bool {
        false
    }
}

pub(super) use system::asleep;
