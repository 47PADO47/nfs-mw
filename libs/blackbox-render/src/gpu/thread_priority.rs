//! Threads whose work may wait.

/// The calling thread runs only on time no other thread wants, until it ends.
#[cfg(windows)]
#[allow(unsafe_code, reason = "a plain call on the calling thread")]
pub(super) fn yield_to_others() {
    use windows::Win32::System::Threading::{GetCurrentThread, SetThreadPriority, THREAD_PRIORITY_LOWEST};
    // SAFETY: the handle of the calling thread is always valid.
    if let Err(e) = unsafe { SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_LOWEST) } {
        log::debug!("a background thread keeps its priority: {e}");
    }
}

#[cfg(not(windows))]
pub(super) fn yield_to_others() {}

/// Somebody waits for `thread`: it runs as any other again.
#[cfg(windows)]
#[allow(unsafe_code, reason = "a plain call on a thread this program owns")]
pub(super) fn finish_soon(thread: &std::thread::JoinHandle<()>) {
    use std::os::windows::io::AsRawHandle;
    use windows::Win32::Foundation::HANDLE;
    use windows::Win32::System::Threading::{SetThreadPriority, THREAD_PRIORITY_NORMAL};
    // SAFETY: the handle is valid for as long as `thread` is.
    let _ = unsafe { SetThreadPriority(HANDLE(thread.as_raw_handle()), THREAD_PRIORITY_NORMAL) };
}

#[cfg(not(windows))]
pub(super) fn finish_soon(_: &std::thread::JoinHandle<()>) {}
