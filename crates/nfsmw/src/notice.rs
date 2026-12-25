//! A window with one message for the player, for when the game itself has to close.
//!
//! The window belongs to a second, short-lived process: the game can end and give back its memory at once, while the
//! message stays until the player closes it.

/// Holds the text for a process that is started only to show it.
const TEXT: &str = "NFSMW_ERROR_NOTICE";

/// Shows `text` in a window of its own and returns at once. Only Windows has the window; the log has the text as well.
pub fn show(text: &str) {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let started = std::env::current_exe()
            .and_then(|exe| std::process::Command::new(exe).env(TEXT, text).creation_flags(CREATE_NO_WINDOW).spawn());
        if let Err(e) = started {
            log::warn!("the message could not be shown in a window: {e}");
        }
    }
    #[cfg(not(windows))]
    let _ = (TEXT, text);
}

/// In a process started by [`show`]: shows the message, waits until it is closed and returns `true`.
pub fn run_if_asked() -> bool {
    let Ok(text) = std::env::var(TEXT) else { return false };
    window(&text);
    true
}

#[cfg(windows)]
#[allow(unsafe_code, reason = "the system's message box")]
fn window(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_SETFOREGROUND, MessageBoxW};
    use windows::core::HSTRING;
    let (text, title) = (HSTRING::from(text), HSTRING::from(crate::i18n::t!("menus-game-title")));
    // SAFETY: both strings outlive the call, which returns when the player closes the window.
    unsafe { MessageBoxW(None, &text, &title, MB_ICONERROR | MB_SETFOREGROUND) };
}

#[cfg(not(windows))]
fn window(text: &str) {
    eprintln!("{text}");
}
