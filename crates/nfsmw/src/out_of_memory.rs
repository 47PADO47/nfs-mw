//! What happens when the graphics card or the PC runs out of memory: the player reads why, the log is written out and
//! the process ends within seconds.
//!
//! The process ends without unwinding. A panic from inside wgpu leaves its locks and the device in a state in which
//! dropping the renderer can wait for minutes. The report comes from a thread that was started beforehand: the failing
//! thread may hold the log's lock or be inside the allocator, so it only waits, and not for long.
#![allow(unsafe_code, reason = "ending the process at once, and the global allocator")]

use std::cell::Cell;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering::SeqCst};
use std::thread::Thread;
use std::time::{Duration, Instant};

/// The exit code of a run that ended this way (`ENOMEM`).
pub const EXIT_CODE: u8 = 12;
/// How long the report may take before the process ends without it.
const REPORT_TIME: Duration = Duration::from_secs(3);
/// Memory set aside at the start, so that there is some for the report.
const RESERVE: usize = 8 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Memory {
    Graphics = 1,
    System = 2,
}

static REPORTER: OnceLock<Thread> = OnceLock::new();
/// The [`Memory`] that ran out first; 0 while the game runs.
static FAILED: AtomicU8 = AtomicU8::new(0);
static REPORTED: AtomicBool = AtomicBool::new(false);
static WINDOW: AtomicBool = AtomicBool::new(false);

thread_local! {
    static IS_REPORTER: Cell<bool> = const { Cell::new(false) };
}

/// Starts the thread that reports, and takes the renderer's out-of-memory errors.
pub fn start() {
    let spawned = std::thread::Builder::new().name("out-of-memory".into()).spawn(|| {
        IS_REPORTER.set(true);
        let reserve = vec![1_u8; RESERVE];
        let memory = loop {
            match FAILED.load(SeqCst) {
                0 => std::thread::park(),
                1 => break Memory::Graphics,
                _ => break Memory::System,
            }
        };
        drop(std::hint::black_box(reserve));
        report(memory);
        REPORTED.store(true, SeqCst);
    });
    match spawned {
        Ok(thread) => _ = REPORTER.set(thread.thread().clone()),
        Err(e) => log::warn!("running out of memory will not be reported: {e}"),
    }
    blackbox_render::on_out_of_memory(|| fail(Memory::Graphics));
}

/// Whether the player also gets a window with the message; hidden runs leave it at the log.
pub fn show_window(show: bool) {
    WINDOW.store(show, SeqCst);
}

/// Reports that `memory` ran out and ends the process. Allocates nothing itself.
pub fn fail(memory: Memory) -> ! {
    // The report ran out of memory too.
    if IS_REPORTER.get() {
        end();
    }
    let _ = FAILED.compare_exchange(0, memory as u8, SeqCst, SeqCst);
    if let Some(reporter) = REPORTER.get() {
        reporter.unpark();
        let started = Instant::now();
        while !REPORTED.load(SeqCst) && started.elapsed() < REPORT_TIME {
            std::thread::sleep(Duration::from_millis(10));
        }
    }
    end()
}

fn report(memory: Memory) {
    let text = match memory {
        Memory::Graphics => crate::i18n::t!("menus-out-of-graphics-memory"),
        Memory::System => crate::i18n::t!("menus-out-of-memory"),
    };
    log::error!("{text}");
    log::logger().flush();
    if WINDOW.load(SeqCst) {
        crate::notice::show(&text);
    }
}

/// Ends the process without running anything else in it: no destructors, exit handlers or driver clean-up.
fn end() -> ! {
    #[cfg(windows)]
    {
        use windows::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
        // SAFETY: ends this process, which has nothing left to do.
        let _ = unsafe { TerminateProcess(GetCurrentProcess(), EXIT_CODE.into()) };
        std::process::abort()
    }
    #[cfg(not(windows))]
    {
        unsafe extern "C" {
            fn _exit(code: std::ffi::c_int) -> !;
        }
        // SAFETY: ends this process, which has nothing left to do.
        unsafe { _exit(EXIT_CODE.into()) }
    }
}

/// mimalloc, with [`fail`] where the PC has no memory left.
#[cfg(feature = "mimalloc")]
pub struct Allocator;

// SAFETY: every call goes to mimalloc unchanged, and so does its answer.
#[cfg(feature = "mimalloc")]
unsafe impl std::alloc::GlobalAlloc for Allocator {
    unsafe fn alloc(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: the caller keeps `GlobalAlloc`'s contract.
        checked(unsafe { mimalloc::MiMalloc.alloc(layout) }, layout.size())
    }

    unsafe fn alloc_zeroed(&self, layout: std::alloc::Layout) -> *mut u8 {
        // SAFETY: as above.
        checked(unsafe { mimalloc::MiMalloc.alloc_zeroed(layout) }, layout.size())
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: std::alloc::Layout, size: usize) -> *mut u8 {
        // SAFETY: as above.
        checked(unsafe { mimalloc::MiMalloc.realloc(ptr, layout, size) }, size)
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: std::alloc::Layout) {
        // SAFETY: as above.
        unsafe { mimalloc::MiMalloc.dealloc(ptr, layout) }
    }
}

#[cfg(feature = "mimalloc")]
#[inline]
fn checked(ptr: *mut u8, size: usize) -> *mut u8 {
    if ptr.is_null() {
        refused(size);
    }
    ptr
}

/// An allocation failed. The caller deals with it unless the PC is really out of memory: some callers ask for a size
/// read from a file and take a refusal.
#[cfg(feature = "mimalloc")]
#[cold]
fn refused(size: usize) {
    #[cfg(windows)]
    {
        use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
        let mut status = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        // SAFETY: the call writes only within this correctly sized, live structure.
        let known = unsafe { GlobalMemoryStatusEx(&raw mut status) }.is_ok();
        if known && exhausted(size as u64, status.ullAvailPageFile, status.ullTotalPageFile) {
            fail(Memory::System);
        }
    }
    #[cfg(not(windows))]
    let _ = size;
}

/// Whether a refused request for `size` bytes means the PC is out of memory, with `available` of `total` bytes left.
#[cfg(all(feature = "mimalloc", windows))]
fn exhausted(size: u64, available: u64, total: u64) -> bool {
    /// The system refuses a little before its count reaches zero.
    const MARGIN: u64 = 256 << 20;
    size <= total && available < size + MARGIN
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHILD: &str = "NFSMW_TEST_OUT_OF_MEMORY_CHILD";

    /// Runs the test `name` in a process of its own; returns its exit code and output, and how long it took.
    fn in_child(name: &str) -> (Option<i32>, String, Duration) {
        let started = Instant::now();
        let child = std::process::Command::new(std::env::current_exe().expect("the test binary has a path"))
            .args(["--exact", &format!("out_of_memory::tests::{name}"), "--nocapture"])
            .env(CHILD, "1")
            .output()
            .expect("the test binary starts");
        (child.status.code(), String::from_utf8_lossy(&child.stderr).into_owned(), started.elapsed())
    }

    fn is_child() -> bool {
        std::env::var_os(CHILD).is_some()
    }

    /// Waits for ever when it is dropped, as the renderer can after a failed allocation.
    struct NeverDropped;
    impl Drop for NeverDropped {
        fn drop(&mut self) {
            std::thread::sleep(Duration::from_secs(600));
        }
    }

    #[test]
    fn a_full_graphics_card_ends_the_game_with_a_message() {
        if is_child() {
            env_logger::init();
            start();
            let _renderer = NeverDropped;
            blackbox_render::simulate_out_of_memory();
            unreachable!("the process has ended");
        }
        let (code, output, took) = in_child("a_full_graphics_card_ends_the_game_with_a_message");
        assert_eq!(code, Some(EXIT_CODE.into()), "{output}");
        assert!(output.contains("graphics card ran out of memory"), "{output}");
        assert!(took < Duration::from_secs(10), "{took:?}");
    }

    #[test]
    fn a_stuck_report_does_not_keep_the_game_open() {
        if is_child() {
            env_logger::init();
            start();
            let _held = std::io::stderr().lock();
            fail(Memory::System);
        }
        let (code, output, took) = in_child("a_stuck_report_does_not_keep_the_game_open");
        assert_eq!(code, Some(EXIT_CODE.into()), "{output}");
        assert!(took < REPORT_TIME + Duration::from_secs(10), "{took:?}");
    }

    #[cfg(all(feature = "mimalloc", windows))]
    #[test]
    fn a_refused_request_is_fatal_only_when_the_pc_is_out_of_memory() {
        const GIB: u64 = 1 << 30;
        assert!(exhausted(4096, 0, 32 * GIB));
        assert!(exhausted(2 * GIB, GIB, 32 * GIB));
        assert!(!exhausted(4096, 8 * GIB, 32 * GIB));
        // A size read from a damaged file.
        assert!(!exhausted(1 << 50, 8 * GIB, 32 * GIB));
    }
}
