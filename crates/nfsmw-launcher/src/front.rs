//! Which program's window is in front, for the change from the launcher to the game.
//!
//! Windows lets a program put its window in front only while the player is in the program that started it. A launcher that
//! minimises itself at once gives the front to whatever window lies below, and the game then opens behind that one.

/// Lets the game of this process take the front from the launcher.
#[cfg(windows)]
#[allow(unsafe_code, reason = "a plain system call")]
pub fn offer(process: u32) {
    use windows::Win32::UI::WindowsAndMessaging::AllowSetForegroundWindow;
    // SAFETY: the call takes a number; one that is no process fails without harm.
    if let Err(error) = unsafe { AllowSetForegroundWindow(process) } {
        log::debug!("the launcher is not in front itself: {error}");
    }
}

/// Whether one of the launcher's own windows is in front. Also while none is: the front is then on its way to another.
#[cfg(windows)]
#[allow(unsafe_code, reason = "plain system calls")]
pub fn is_own() -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
    let mut process = 0;
    // SAFETY: `process` outlives the call, and a window that has just gone leaves it 0.
    unsafe { GetWindowThreadProcessId(GetForegroundWindow(), Some(&mut process)) };
    process == 0 || process == std::process::id()
}

/// Other systems decide by themselves which window comes in front.
#[cfg(not(windows))]
pub fn offer(_: u32) {}

#[cfg(not(windows))]
pub fn is_own() -> bool {
    false
}
