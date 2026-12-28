//! What the player sees from the first moment until the game draws its own first picture: a small window of its own, on a
//! thread of its own (`window.rs`), so it answers Windows whatever the game is busy with. The game's window stays hidden
//! until it has a picture, then takes the place of this one.
//!
//! It is drawn without the graphics card (`picture.rs`). A start that builds many shaders says so, with the count.
//! Only Windows has it; elsewhere the game's window opens as it always did.

#[cfg(any(windows, test))]
mod picture;
#[cfg(windows)]
#[allow(unsafe_code, reason = "a plain system window")]
mod window;

use std::time::{Duration, Instant};

use bevy_app::AppExit;
use bevy_ecs::prelude::*;
use bevy_window::{PrimaryWindow, Window, WindowPosition};

use super::host::Host;
use crate::settings::{Settings, UiStyle, WindowMode};

/// Frames the game draws behind this window before it is shown: the first ones have no menu yet.
const FRAMES_BEHIND: u32 = 3;
/// Frames both windows stay up, so the desktop does not show between them.
const FRAMES_BOTH: u8 = 3;

/// The game's window is shown this long after its renderer exists, whatever it has drawn: never a game without a window.
/// Long, because a slow processor builds shaders for a minute or more, and says so meanwhile.
const LONGEST_WAIT: Duration = Duration::from_secs(120);

/// How the window looks and where it opens.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Look {
    custom: bool,
    /// The size of its picture for a windowed game; `None` covers the monitor.
    size: Option<[u32; 2]>,
    /// The monitor of the settings by its number; `None` takes the one the system opens windows on.
    monitor: Option<usize>,
    primary: bool,
}

impl Look {
    fn of(settings: &Settings) -> Self {
        use crate::settings::{Monitor, Resolution};
        let size = match settings.resolution {
            Resolution::Native => [1280, 720],
            Resolution::Pixels { width, height } => [width, height],
        };
        Self {
            custom: settings.ui_style != UiStyle::Original,
            size: (settings.window_mode == WindowMode::Windowed).then_some(size),
            monitor: match settings.monitor {
                Monitor::Index(index) => Some(index),
                Monitor::Current | Monitor::Primary => None,
            },
            primary: settings.monitor == Monitor::Primary,
        }
    }
}

/// Opens the window. `hidden` runs (screenshots, benchmarks) have none.
pub fn open(settings: &Settings, hidden: bool) {
    if hidden {
        return;
    }
    #[cfg(windows)]
    window::open(Look::of(settings));
    #[cfg(not(windows))]
    let _ = Look::of(settings);
}

/// Whether the start screen is up. The game's window opens hidden then.
pub(super) fn is_open() -> bool {
    #[cfg(windows)]
    return window::is_open();
    #[cfg(not(windows))]
    return false;
}

/// Keeps `window` out of sight while the start screen is up, on the monitor the start screen is on.
pub(super) fn hide_behind(window: &mut Window) {
    #[cfg(windows)]
    if let Some(at) = window::position() {
        window.visible = false;
        window.position = WindowPosition::At(at.into());
    }
    #[cfg(not(windows))]
    let _ = (window, WindowPosition::Automatic);
}

/// Where the change from the start screen to the game's window is.
#[derive(Default)]
pub(super) enum Handover {
    #[default]
    Waiting,
    Both(u8),
    Done,
}

/// Shows the game's window once it has a picture, and closes the start screen a moment later.
pub(super) fn hand_over(
    mut host: NonSendMut<Host>,
    mut state: Local<Handover>,
    mut drawing_since: Local<Option<Instant>>,
    mut window: Single<&mut Window, With<PrimaryWindow>>,
) {
    match *state {
        Handover::Done => {}
        Handover::Waiting if !is_open() => *state = Handover::Done,
        Handover::Waiting => {
            let host = &mut *host;
            let Some(renderer) = host.renderer.as_mut() else { return };
            let late = drawing_since.get_or_insert_with(Instant::now).elapsed() > LONGEST_WAIT;
            // The menu's room and car come after its first frames, and bring shaders of their own.
            let shown = host.frames >= FRAMES_BEHIND && !host.ui_loading && host.scene.ready();
            if !late && !(shown && renderer.pipelines_ready()) {
                return;
            }
            window.visible = true;
            window.focused = true;
            *state = Handover::Both(FRAMES_BOTH);
        }
        Handover::Both(0) => {
            #[cfg(windows)]
            window::close();
            *state = Handover::Done;
        }
        Handover::Both(left) => *state = Handover::Both(left - 1),
    }
}

/// Takes the game's window off the screen as soon as the game ends. What is left to do, such as a shader that the driver
/// is in the middle of, would otherwise leave it there without an answer.
pub(super) fn hide_ended(mut exits: MessageReader<AppExit>) {
    let ended = exits.read().next().is_some();
    #[cfg(windows)]
    if ended {
        window::hide_own();
    }
    #[cfg(not(windows))]
    let _ = ended;
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Monitor, Partial, Resolution};

    #[test]
    fn it_opens_where_and_as_large_as_the_game_will() {
        let mut settings = Settings::from(Partial::default());
        settings.window_mode = WindowMode::Borderless;
        assert_eq!(Look::of(&settings).size, None, "a borderless game covers the monitor");
        settings.window_mode = WindowMode::Windowed;
        assert_eq!(Look::of(&settings).size, Some([1280, 720]));
        settings.resolution = Resolution::Pixels { width: 1600, height: 900 };
        settings.monitor = Monitor::Index(1);
        let look = Look::of(&settings);
        assert_eq!((look.size, look.monitor, look.primary), (Some([1600, 900]), Some(1), false));
    }

    #[test]
    fn a_hidden_run_has_no_start_screen() {
        open(&Settings::from(Partial::default()), true);
        assert!(!is_open());
    }
}
