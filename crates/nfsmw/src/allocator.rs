//! The start and thread-exit hooks of mimalloc in a Windows GNU build.
//!
//! mimalloc enters its hooks in the executable's TLS callback table with `#pragma const_seg`, which only MSVC
//! understands: a build by GCC keeps the functions out of the table and the linker then drops them. Without the first
//! hook mimalloc takes the process to be still loading for as long as it runs: it makes no arenas, takes every page
//! straight from the system and purges nothing. Without the second one a thread that ends never gives its pages up.
//! Each world load reads its sections on threads of its own, so every load left about half a gigabyte of nearly empty
//! pages behind. The two callbacks here take the places the hooks were meant to have.
#![allow(unsafe_code, reason = "the loader's TLS callback table and mimalloc's own entry points")]

use std::ffi::c_void;

const PROCESS_ATTACH: u32 = 1;
const THREAD_DETACH: u32 = 3;

type TlsCallback = unsafe extern "system" fn(*mut c_void, u32, *mut c_void);

unsafe extern "C" {
    /// What mimalloc's own hook calls when the process starts. Not part of its public header: a release that renames
    /// it fails to link here.
    fn _mi_auto_process_init();
    /// Give up the pages of the calling thread, so other threads can use what is free in them.
    fn mi_thread_done();
    #[cfg(test)]
    fn _mi_preloading() -> bool;
}

/// Called before the C runtime starts, as mimalloc does it.
// SAFETY: the linker collects `.CRT$XL*` into the null-terminated TLS callback table, whose entries have this type.
#[used]
#[unsafe(link_section = ".CRT$XLB")]
static START: TlsCallback = start;

/// Called after the thread's own destructors (`.CRT$XLB` to `.CRT$XLD`), which still free memory.
// SAFETY: as for `START`.
#[used]
#[unsafe(link_section = ".CRT$XLY")]
static THREAD_END: TlsCallback = thread_end;

unsafe extern "system" fn start(_module: *mut c_void, reason: u32, _reserved: *mut c_void) {
    if reason == PROCESS_ATTACH {
        // SAFETY: the loader calls this once, on the main thread, before any other code of the process allocates.
        unsafe { _mi_auto_process_init() };
    }
}

unsafe extern "system" fn thread_end(_module: *mut c_void, reason: u32, _reserved: *mut c_void) {
    if reason == THREAD_DETACH {
        // SAFETY: called on the ending thread; mimalloc takes a later allocation or free on it too.
        unsafe { mi_thread_done() };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BLOCK: usize = 48 << 10;
    const BLOCKS_PER_THREAD: usize = 256;

    fn private_commit() -> usize {
        use windows::Win32::System::{ProcessStatus::*, Threading::GetCurrentProcess};
        let mut memory =
            PROCESS_MEMORY_COUNTERS_EX { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32, ..Default::default() };
        // SAFETY: the call writes only within this correctly sized, live structure.
        unsafe { GetProcessMemoryInfo(GetCurrentProcess(), (&raw mut memory).cast(), memory.cb) }
            .expect("the process can read its own counters");
        memory.PrivateUsage
    }

    #[test]
    fn mimalloc_knows_the_process_has_started() {
        // SAFETY: reads one flag.
        assert!(!unsafe { _mi_preloading() });
    }

    /// Threads that each load 12 MiB, keep one block of it and end, as the section loaders do. Runs in a process of
    /// its own, where nothing else allocates.
    #[test]
    fn ended_threads_leave_their_free_memory_to_others() {
        const CHILD: &str = "NFSMW_TEST_ALLOCATOR_CHILD";
        if std::env::var_os(CHILD).is_none() {
            let name = "allocator::tests::ended_threads_leave_their_free_memory_to_others";
            let child = std::process::Command::new(std::env::current_exe().expect("the test binary has a path"))
                .args(["--exact", name, "--nocapture"])
                .env(CHILD, "1")
                .output()
                .expect("the test binary starts");
            assert!(child.status.success(), "{}", String::from_utf8_lossy(&child.stderr));
            return;
        }
        let load = || {
            let mut blocks: Vec<Vec<u8>> = (0..BLOCKS_PER_THREAD).map(|_| vec![1; BLOCK]).collect();
            blocks.swap_remove(BLOCKS_PER_THREAD / 2)
        };
        let run = |threads: usize| -> Vec<Vec<u8>> {
            (0..threads).map(|_| std::thread::spawn(load).join().expect("the loader ends")).collect()
        };
        let first = run(8);
        let before = private_commit();
        let later = run(64);
        let grown = private_commit().saturating_sub(before);
        assert_eq!(first.len() + later.len(), 72);
        // The threads allocated 768 MiB in all and kept 3 MiB.
        assert!(grown < 96 << 20, "64 ended threads left {} MiB committed", grown >> 20);
    }
}
