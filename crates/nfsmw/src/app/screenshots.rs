//! Player screenshots. Request the actual displayed frame before drawing the UI. A bounded
//! worker owns the GPU readback, PNG encoder and clipboard, including clipboard ownership on X11.
use std::borrow::Cow;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, SyncSender};
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use bevy_ecs::prelude::{Entity, Local, MessageReader, NonSendMut, Res, Single, With};
use bevy_input::{ButtonState, keyboard::KeyCode};
use bevy_window::{PrimaryWindow, Window, WindowEvent};
use blackbox_gfx::{RenderBackend, RgbaImage, capture::FrameReadback};

use super::Host;
use crate::input::{Action, ActionState, Bindings, Source};

#[derive(Default)]
pub(crate) struct Screenshots {
    held: bool,
    requested: bool,
    notice: Option<(Instant, &'static str)>,
    worker: Option<Worker>,
}

pub(super) fn prepare(
    mut host: NonSendMut<Host>,
    window: Single<(Entity, &Window), With<PrimaryWindow>>,
    mut events: MessageReader<WindowEvent>,
    mut focused: Local<bool>,
    actions: Res<ActionState>,
    bindings: Res<Bindings>,
) {
    if host.screenshot.is_some() {
        return;
    }
    let (id, window) = *window;
    // Keep an edge that reached the focused game just before an OS overlay took focus.
    let mut pressed = false;
    for event in events.read() {
        match event {
            WindowEvent::WindowFocused(event) if event.window == id => *focused = event.focused,
            WindowEvent::KeyboardFocusLost(_) => *focused = false,
            WindowEvent::KeyboardInput(key)
                if key.window == id
                    && *focused
                    && !key.repeat
                    && key.state == ButtonState::Pressed
                    && key.key_code == KeyCode::PrintScreen =>
            {
                pressed = true
            }
            _ => {}
        }
    }
    *focused = window.focused;
    let snapshot = (pressed || (window.focused && print_screen_down()))
        && bindings
            .0
            .iter()
            .any(|b| b.action == Action::Screenshot && b.source == Source::Key(KeyCode::PrintScreen) && b.scale > 0.5);
    host.screenshots.update(actions.pressed(Action::Screenshot) || snapshot, window.focused || snapshot);
}

#[cfg(windows)]
#[allow(unsafe_code, reason = "read the Print Screen key state without registering a system shortcut")]
fn print_screen_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_SNAPSHOT};
    // Windows may deliver the key event only on release. Sample the high bit while focused.
    // SAFETY: VK_SNAPSHOT is a valid virtual key. No pointers or global hotkeys are involved.
    unsafe { GetAsyncKeyState(i32::from(VK_SNAPSHOT.0)) < 0 }
}

#[cfg(not(windows))]
fn print_screen_down() -> bool {
    false
}

impl Screenshots {
    fn update(&mut self, down: bool, focused: bool) {
        self.requested = focused && down && !self.held;
        self.held = down;
        if let Some(worker) = &mut self.worker {
            while let Ok(message) = worker.done.try_recv() {
                worker.pending -= 1;
                self.notice = Some((Instant::now(), message));
            }
        }
        // Even a second picture taken immediately must not include the first one's toast.
        if self.requested {
            self.notice = None;
        }
    }

    pub(crate) fn notice(&self) -> Option<&'static str> {
        let (since, text) = self.notice?;
        (since.elapsed() < Duration::from_millis(1500)).then_some(text)
    }

    pub(super) fn submit(&mut self, renderer: &mut dyn RenderBackend) {
        if !std::mem::take(&mut self.requested) {
            return;
        }
        if let Err(e) = self.enqueue(renderer) {
            log::warn!("Screenshot failed: {e:#}");
            self.notice = Some((Instant::now(), "Screenshot failed"));
        }
    }

    fn enqueue(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        if self.worker.is_none() {
            self.worker = Some(Worker::start()?);
        }
        let worker = self.worker.as_mut().unwrap();
        anyhow::ensure!(worker.pending < LIMIT, "screenshot queue full");
        let job = Job { name: capture_stamp(), read: renderer.capture_next_frame()? };
        worker.send.try_send(job).map_err(|_| anyhow::anyhow!("screenshot worker unavailable"))?;
        worker.pending += 1;
        Ok(())
    }
}

const LIMIT: usize = 3;

// Record the time at the key press, before the worker waits for the GPU.
#[cfg(windows)]
#[allow(unsafe_code, reason = "read the Windows local clock")]
fn capture_stamp() -> String {
    // SAFETY: the Windows binding supplies its own output buffer and returns the value by copy.
    let time = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!(
        "{:04}-{:02}-{:02}T{:02}-{:02}-{:02}.{:03}",
        time.wYear, time.wMonth, time.wDay, time.wHour, time.wMinute, time.wSecond, time.wMilliseconds
    )
}

#[cfg(not(windows))]
fn capture_stamp() -> String {
    format!("{:.3}", jiff::Timestamp::now()).replace(':', "-")
}

struct Job {
    name: String,
    read: FrameReadback,
}

struct Worker {
    send: SyncSender<Job>,
    done: Receiver<&'static str>,
    pending: usize,
}

impl Worker {
    fn start() -> Result<Self> {
        let (send, jobs) = mpsc::sync_channel::<Job>(LIMIT);
        let (report, done) = mpsc::channel();
        std::thread::Builder::new().name("screenshots".into()).spawn(move || {
            let mut clipboard = None;
            for job in jobs {
                let message = match (job.read)() {
                    Ok(image) => deliver(&image, folder(), &job.name, |image| copy(&mut clipboard, image)),
                    Err(e) => {
                        log::warn!("Screenshot readback failed: {e}");
                        "Screenshot failed"
                    }
                };
                let _ = report.send(message);
            }
        })?;
        Ok(Self { send, done, pending: 0 })
    }
}

fn folder() -> Result<PathBuf> {
    let user = directories::UserDirs::new().context("missing user directory")?;
    let pictures = user.picture_dir().map(Path::to_owned).unwrap_or_else(|| user.home_dir().join("Pictures"));
    Ok(pictures.join("NFS Most Wanted"))
}

fn copy(clipboard: &mut Option<arboard::Clipboard>, image: &RgbaImage) -> Result<()> {
    for attempt in 0..=4 {
        let result = (|| {
            if clipboard.is_none() {
                *clipboard = Some(arboard::Clipboard::new()?);
            }
            clipboard.as_mut().unwrap().set_image(arboard::ImageData {
                width: image.width as usize,
                height: image.height as usize,
                bytes: Cow::Borrowed(&image.rgba),
            })
        })();
        match result {
            Ok(()) => return Ok(()),
            Err(arboard::Error::ClipboardOccupied) if attempt < 4 => std::thread::sleep(Duration::from_millis(25)),
            Err(e) => return Err(e.into()),
        }
    }
    unreachable!()
}

fn deliver(
    image: &RgbaImage,
    folder: Result<PathBuf>,
    name: &str,
    copy_image: impl FnOnce(&RgbaImage) -> Result<()>,
) -> &'static str {
    let copied = copy_image(image);
    let saved = folder.and_then(|folder| {
        let mut path = folder.join(format!("{name}.png"));
        let mut suffix = 1;
        while path.try_exists()? {
            path = folder.join(format!("{name}-{suffix}.png"));
            suffix += 1;
        }
        super::screenshot::save(&path, (image.width, image.height), &image.rgba, "")?;
        log::info!("Screenshot saved to {}", path.display());
        Ok(())
    });
    if let Err(e) = &copied {
        log::warn!("Screenshot clipboard failed: {e:#}");
    }
    if let Err(e) = &saved {
        log::warn!("Screenshot save failed: {e:#}");
    }
    match (saved.is_ok(), copied.is_ok()) {
        (true, true) => "Screenshot saved",
        (true, false) => "Screenshot saved (clipboard unavailable)",
        (false, true) => "Screenshot copied (save failed)",
        (false, false) => "Screenshot failed",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screenshot_requires_a_focused_edge_and_clears_the_previous_notice() {
        let mut state = Screenshots::default();
        state.update(true, false);
        assert!(!state.requested);
        state.update(true, true);
        assert!(!state.requested);
        state.update(false, true);
        state.notice = Some((Instant::now(), "Screenshot saved"));
        assert!(state.notice().is_some());
        state.update(true, true);
        assert!(state.requested && state.notice().is_none());
        state.update(true, true);
        assert!(!state.requested);
    }

    #[test]
    fn screenshot_sends_the_same_pixels_to_png_and_clipboard() {
        let folder = std::env::temp_dir().join(format!("nfsmw-screenshot-{}", std::process::id()));
        let name = capture_stamp();
        #[cfg(windows)]
        {
            assert_eq!(name.len(), 23);
            assert_eq!(&name[19..20], ".");
            assert!(name[20..].bytes().all(|b| b.is_ascii_digit()));
        }
        let image = RgbaImage::new(2, 1, vec![255, 0, 9, 255, 1, 2, 200, 255]).unwrap();
        let mut copied = None;
        let msg = deliver(&image, Ok(folder.clone()), &name, |img| {
            copied = Some(img.clone());
            Ok(())
        });
        assert_eq!(msg, "Screenshot saved");
        let path = folder.join(format!("{name}.png"));
        let bytes = std::fs::read(&path).unwrap();
        // Two presses can share even the same millisecond.
        let second = RgbaImage::new(1, 1, vec![0, 0, 0, 255]).unwrap();
        assert_eq!(deliver(&second, Ok(folder.clone()), &name, |_| Ok(())), "Screenshot saved");
        let next = folder.join(format!("{name}-1.png"));
        assert_ne!(std::fs::read(&next).unwrap(), bytes);
        assert_eq!(std::fs::read(&path).unwrap(), bytes);
        std::fs::remove_file(next).unwrap();
        std::fs::remove_file(path).unwrap();
        let _ = std::fs::remove_dir(folder);
        let mut png = png::Decoder::new(std::io::Cursor::new(bytes)).read_info().unwrap();
        let mut pixels = [0; 8];
        let info = png.next_frame(&mut pixels).unwrap();
        assert_eq!((info.width, info.height), (2, 1));
        assert_eq!(copied.unwrap().rgba, pixels);
        assert_eq!(image.rgba, pixels);
    }
}
