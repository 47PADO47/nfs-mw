//! Freed memory goes back to the system on a thread of its own.
//!
//! mimalloc has no background thread. Memory that was freed and stays unused for a second is given back by whichever
//! thread allocates next, in one go, and that is nearly always the frame thread. After a car or a set of map sections
//! was dropped that took 20 to 45 ms of one frame. Here the frame thread never finds the delay over, and a thread that
//! draws nothing gives back everything that is free, once a second.
#![allow(unsafe_code, reason = "mimalloc's options and collection have no safe wrapper")]

use std::ffi::{c_int, c_long};
use std::time::Duration;

/// `mi_option_purge_delay` of mimalloc v3's `mi_option_e`: how long freed memory stays, in milliseconds.
const PURGE_DELAY: c_int = 15;
/// Long enough that no other thread sees it pass between two turns of the thread here. Not -1: then mimalloc does not
/// even note what could be given back.
const NEVER_ELSEWHERE_MS: c_long = 60 * 60 * 1000;
const INTERVAL: Duration = Duration::from_secs(1);

unsafe extern "C" {
    fn mi_option_set(option: c_int, value: c_long);
    #[cfg(test)]
    fn mi_option_get(option: c_int) -> c_long;
    fn mi_thread_init();
    fn mi_collect(force: bool);
}

/// Starts the thread. With `MIMALLOC_PURGE_DELAY` in the environment mimalloc keeps its own way, with that delay.
pub fn start() {
    if std::env::var_os("MIMALLOC_PURGE_DELAY").is_some() {
        return;
    }
    let spawned = std::thread::Builder::new().name("memory-purge".into()).spawn(|| {
        // SAFETY: prepares mimalloc's state of the calling thread; a second call does nothing. Without it a thread
        // that never allocated has nothing to collect from.
        unsafe { mi_thread_init() };
        loop {
            std::thread::sleep(INTERVAL);
            let _trace = blackbox_trace::scope("Memory: give back freed pages");
            // SAFETY: takes no pointers and may run on any thread beside the others' allocations.
            unsafe { mi_collect(true) };
        }
    });
    match spawned {
        // SAFETY: sets one atomic option.
        Ok(_) => unsafe { mi_option_set(PURGE_DELAY, NEVER_ELSEWHERE_MS) },
        Err(e) => log::warn!("freed memory is given back on the frame thread: {e}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The options have no names at run time; a release that moves them would have us set another one.
    #[test]
    fn the_option_is_the_purge_delay() {
        if std::env::var_os("MIMALLOC_PURGE_DELAY").is_none() {
            // SAFETY: reads one atomic option.
            assert_eq!(unsafe { mi_option_get(PURGE_DELAY) }, 1000);
        }
    }
}
