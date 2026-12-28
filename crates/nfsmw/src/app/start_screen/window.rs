//! The start screen's window and the thread that owns it.

use std::sync::atomic::{AtomicIsize, Ordering};
use std::sync::mpsc;
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use blackbox_gpu_passes::compile;
use windows::Win32::Foundation::{COLORREF, HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BeginPaint, CreateSolidBrush, DIB_RGB_COLORS, DeleteObject, EndPaint,
    EnumDisplayMonitors, FillRect, GetDC, GetMonitorInfoW, HDC, HGDIOBJ, HMONITOR, MONITOR_DEFAULTTOPRIMARY,
    MONITORINFO, MonitorFromPoint, MonitorFromWindow, PAINTSTRUCT, ReleaseDC, SetDIBitsToDevice, UpdateWindow,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::{GetCurrentProcess, GetCurrentThreadId, TerminateProcess};
use windows::Win32::UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetThreadDpiAwarenessContext};
use windows::Win32::UI::WindowsAndMessaging::{
    AdjustWindowRectEx, CREATESTRUCTW, CW_USEDEFAULT, CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW,
    EnumThreadWindows, GWLP_USERDATA, GetClientRect, GetForegroundWindow, GetMessageW, GetWindowLongPtrW, IDC_ARROW,
    IsWindowVisible, LoadCursorW, LoadIconW, MSG, MoveWindow, PostMessageW, PostQuitMessage, RegisterClassW, SW_HIDE,
    SW_SHOW, SetForegroundWindow, SetTimer, SetWindowLongPtrW, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WM_APP,
    WM_CLOSE, WM_DESTROY, WM_DISPLAYCHANGE, WM_ERASEBKGND, WM_NCCREATE, WM_PAINT, WM_TIMER, WNDCLASSW, WS_CAPTION,
    WS_EX_APPWINDOW, WS_MINIMIZEBOX, WS_POPUP, WS_SYSMENU,
};
use windows::core::{HSTRING, PCWSTR, w};

use super::Look;
use super::picture::{self, State, Words};
use crate::i18n::t;

/// How often the picture moves on.
const FRAME_MS: u32 = 33;
/// How long the start waits for the window; without it the game goes on by itself.
const OPEN_LIMIT: Duration = Duration::from_millis(500);
/// Asks the window to close.
const LEAVE: u32 = WM_APP + 1;

/// The open window, 0 when there is none.
static WINDOW: AtomicIsize = AtomicIsize::new(0);
/// The top left of the monitor or, for a windowed game, of the window itself.
static POSITION: Mutex<Option<[i32; 2]>> = Mutex::new(None);

pub(super) fn open(look: Look) {
    let (opened, wait) = mpsc::channel();
    let thread = std::thread::Builder::new().name("start screen".into()).spawn(move || run(look, opened));
    match thread {
        Ok(_) => {
            let _ = wait.recv_timeout(OPEN_LIMIT);
        }
        Err(e) => log::warn!("no start screen: {e}"),
    }
}

pub(super) fn is_open() -> bool {
    WINDOW.load(Ordering::Acquire) != 0
}

pub(super) fn position() -> Option<[i32; 2]> {
    let at = *POSITION.lock().unwrap_or_else(PoisonError::into_inner);
    at.filter(|_| is_open())
}

/// Closes the window. When it is in front, the calling thread's window, the game's, comes in front first: else Windows may
/// choose another program's.
pub(super) fn close() {
    let window = HWND(WINDOW.load(Ordering::Acquire) as *mut _);
    if window.0.is_null() {
        return;
    }
    // SAFETY: plain window calls; a window that has just gone makes them fail without harm.
    unsafe {
        if GetForegroundWindow() == window {
            let _ = EnumThreadWindows(GetCurrentThreadId(), Some(bring_forward), LPARAM(0));
        }
    }
    // SAFETY: posting to a window that has just gone fails without harm.
    let _ = unsafe { PostMessageW(Some(window), LEAVE, WPARAM(0), LPARAM(0)) };
}

/// Puts the first window that shows in front.
unsafe extern "system" fn bring_forward(window: HWND, _: LPARAM) -> windows::core::BOOL {
    // SAFETY: the enumeration hands out windows that exist.
    unsafe {
        if !IsWindowVisible(window).as_bool() {
            return true.into();
        }
        let _ = SetForegroundWindow(window);
    }
    false.into()
}

/// Hides every window of the calling thread.
pub(super) fn hide_own() {
    unsafe extern "system" fn hide(window: HWND, _: LPARAM) -> windows::core::BOOL {
        // SAFETY: the enumeration hands out windows that exist.
        let _ = unsafe { ShowWindow(window, SW_HIDE) };
        true.into()
    }
    // SAFETY: the callback gets no pointer.
    let _ = unsafe { EnumThreadWindows(GetCurrentThreadId(), Some(hide), LPARAM(0)) };
}

/// What the window's thread keeps for its picture.
struct Screen {
    custom: bool,
    /// It covers its monitor, also after the game changes the monitor's resolution.
    covers: bool,
    opened: Instant,
    /// When the shaders now being built were first seen.
    building: Option<Instant>,
}

impl Screen {
    fn state(&mut self) -> State {
        let progress = compile::progress();
        let busy = progress.built < progress.known;
        let since = self.building.get_or_insert_with(Instant::now).elapsed().as_secs_f32();
        if !busy {
            self.building = None;
        }
        State { clock: self.opened.elapsed().as_secs_f32(), shaders: busy.then_some((since, progress)) }
    }
}

fn run(look: Look, opened: mpsc::Sender<()>) {
    // SAFETY: plain window calls, all on this thread, which owns the window; `screen` outlives it (the loop ends when
    // the window is destroyed).
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let mut screen =
            Screen { custom: look.custom, covers: look.size.is_none(), opened: Instant::now(), building: None };
        let window = match create(look, &mut screen) {
            Ok(window) => window,
            Err(e) => return log::warn!("no start screen: {e}"),
        };
        WINDOW.store(window.0 as isize, Ordering::Release);
        let _ = ShowWindow(window, SW_SHOW);
        let _ = UpdateWindow(window);
        if GetForegroundWindow() != window {
            let _ = SetForegroundWindow(window);
        }
        let _ = opened.send(());
        SetTimer(Some(window), 1, FRAME_MS, None);
        let mut message = MSG::default();
        while GetMessageW(&mut message, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&message);
            DispatchMessageW(&message);
        }
    }
}

unsafe fn create(look: Look, screen: &mut Screen) -> windows::core::Result<HWND> {
    // SAFETY: see `run`.
    unsafe {
        let module: HINSTANCE = GetModuleHandleW(None)?.into();
        let class = w!("nfsmw start screen");
        RegisterClassW(&WNDCLASSW {
            lpfnWndProc: Some(procedure),
            hInstance: module,
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            // The program's own icon, when it has one.
            hIcon: LoadIconW(Some(module), PCWSTR(std::ptr::without_provenance(1))).unwrap_or_default(),
            lpszClassName: class,
            ..Default::default()
        });
        let area = monitor_area(&look);
        let (style, bounds) = match look.size {
            Some(size) => {
                let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
                let mut outer = RECT { left: 0, top: 0, right: size[0] as i32, bottom: size[1] as i32 };
                AdjustWindowRectEx(&mut outer, style, false, WS_EX_APPWINDOW)?;
                let (width, height) = (outer.right - outer.left, outer.bottom - outer.top);
                let left = area.left + ((area.right - area.left - width) / 2).max(0);
                let top = area.top + ((area.bottom - area.top - height) / 2).max(0);
                (style, RECT { left, top, right: left + width, bottom: top + height })
            }
            None => (WS_POPUP, area),
        };
        *POSITION.lock().unwrap_or_else(PoisonError::into_inner) = Some([bounds.left, bounds.top]);
        CreateWindowExW(
            WS_EX_APPWINDOW,
            class,
            &HSTRING::from(t!("menus-game-title")),
            style,
            bounds.left,
            bounds.top,
            bounds.right - bounds.left,
            bounds.bottom - bounds.top,
            None,
            None,
            Some(module),
            Some(std::ptr::from_mut(screen).cast()),
        )
    }
}

/// The whole area of the monitor the game will use.
unsafe fn monitor_area(look: &Look) -> RECT {
    // SAFETY: see `run`; the callback only gets the list, which outlives the call.
    unsafe {
        let mut all: Vec<HMONITOR> = Vec::new();
        let _ = EnumDisplayMonitors(None, None, Some(collect), LPARAM(std::ptr::from_mut(&mut all) as isize));
        let chosen = look.monitor.and_then(|index| all.get(index).copied());
        let monitor = chosen.unwrap_or_else(|| match look.primary {
            true => MonitorFromPoint(Default::default(), MONITOR_DEFAULTTOPRIMARY),
            false => usual_monitor(),
        });
        area_of(monitor)
    }
}

unsafe fn area_of(monitor: HMONITOR) -> RECT {
    let mut info = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
    // SAFETY: `info` has its size set and outlives the call.
    let _ = unsafe { GetMonitorInfoW(monitor, &mut info) };
    info.rcMonitor
}

/// The monitor the system opens a new window on: that of a window made there and never shown.
unsafe fn usual_monitor() -> HMONITOR {
    // SAFETY: see `run`.
    unsafe {
        let at = CW_USEDEFAULT;
        let probe = CreateWindowExW(
            WINDOW_EX_STYLE(0),
            w!("STATIC"),
            w!(""),
            WS_CAPTION,
            at,
            at,
            at,
            at,
            None,
            None,
            None,
            None,
        );
        let window = probe.unwrap_or_default();
        let monitor = MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY);
        let _ = DestroyWindow(window);
        monitor
    }
}

unsafe extern "system" fn collect(monitor: HMONITOR, _: HDC, _: *mut RECT, list: LPARAM) -> windows::core::BOOL {
    // SAFETY: `monitor_area` passes a `Vec<HMONITOR>` that lives through the enumeration.
    unsafe { (*(list.0 as *mut Vec<HMONITOR>)).push(monitor) };
    true.into()
}

unsafe extern "system" fn procedure(window: HWND, message: u32, wide: WPARAM, long: LPARAM) -> LRESULT {
    // SAFETY: the pointer is the `Screen` that `run` keeps until the window is gone, and only this thread uses it.
    unsafe {
        match message {
            WM_NCCREATE => {
                let create = long.0 as *const CREATESTRUCTW;
                SetWindowLongPtrW(window, GWLP_USERDATA, (*create).lpCreateParams as isize);
                DefWindowProcW(window, message, wide, long)
            }
            WM_ERASEBKGND => LRESULT(1),
            WM_PAINT => {
                let mut paint = PAINTSTRUCT::default();
                let dc = BeginPaint(window, &mut paint);
                draw(window, dc, true);
                let _ = EndPaint(window, &paint);
                LRESULT(0)
            }
            WM_TIMER => {
                let dc = GetDC(Some(window));
                draw(window, dc, false);
                ReleaseDC(Some(window), dc);
                LRESULT(0)
            }
            WM_DISPLAYCHANGE => {
                cover(window);
                LRESULT(0)
            }
            WM_CLOSE => {
                let _ = ShowWindow(window, SW_HIDE);
                quit()
            }
            LEAVE => {
                let _ = DestroyWindow(window);
                LRESULT(0)
            }
            WM_DESTROY => {
                WINDOW.store(0, Ordering::Release);
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(window, message, wide, long),
        }
    }
}

/// Fits a window that covers its monitor to the monitor's new size.
unsafe fn cover(window: HWND) {
    // SAFETY: see `procedure`.
    unsafe {
        let screen = GetWindowLongPtrW(window, GWLP_USERDATA) as *const Screen;
        if !screen.as_ref().is_some_and(|screen| screen.covers) {
            return;
        }
        let RECT { left, top, right, bottom } = area_of(MonitorFromWindow(window, MONITOR_DEFAULTTOPRIMARY));
        let _ = MoveWindow(window, left, top, right - left, bottom - top, true);
    }
}

/// The player closed the game before it had started. The game is deep in work that cannot be stopped halfway and has
/// nothing of the player's to save, so the process ends here; the shaders built so far are kept for the next start.
fn quit() -> ! {
    blackbox_gpu_passes::pipeline_cache::save_open();
    // SAFETY: ends this process.
    unsafe {
        let _ = TerminateProcess(GetCurrentProcess(), 0);
    }
    std::process::abort()
}

unsafe fn draw(window: HWND, dc: HDC, whole: bool) {
    // SAFETY: see `procedure`.
    unsafe {
        let screen = GetWindowLongPtrW(window, GWLP_USERDATA) as *mut Screen;
        let Some(screen) = screen.as_mut() else { return };
        let mut area = RECT::default();
        if GetClientRect(window, &mut area).is_err() || area.bottom == 0 {
            return;
        }
        let words = Words {
            loading: t!("menus-loading"),
            shaders: Box::new(|p| t!("menus-preparing-shaders", built = p.built, known = p.known)),
        };
        let strip = picture::strip(screen.custom, [area.right, area.bottom], &screen.state(), &words);
        if whole {
            // Not under the strip, which would blink.
            let above = RECT { bottom: strip.top, ..area };
            let beside = RECT { left: strip.width, top: strip.top, ..area };
            let [r, g, b] = picture::ground(screen.custom).map(u32::from);
            let brush = CreateSolidBrush(COLORREF(r | g << 8 | b << 16));
            FillRect(dc, &above, brush);
            FillRect(dc, &beside, brush);
            let _ = DeleteObject(HGDIOBJ(brush.0));
        }
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: strip.width,
                // Negative: the top row comes first.
                biHeight: -strip.height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let (width, height) = (strip.width as u32, strip.height as u32);
        let pixels = strip.pixels.as_ptr().cast();
        SetDIBitsToDevice(dc, 0, strip.top, width, height, 0, 0, 0, height, pixels, &info, DIB_RGB_COLORS);
    }
}
