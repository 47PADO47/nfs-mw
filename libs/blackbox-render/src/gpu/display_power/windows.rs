//! The state of the session's display from Windows' power notifications.

#![allow(unsafe_code)]

use std::ffi::c_void;
use std::ptr;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, Ordering};

use windows::Win32::Foundation::{ERROR_SUCCESS, HANDLE};
use windows::Win32::System::Power::{
    DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS, POWERBROADCAST_SETTING, PowerSettingRegisterNotification,
};
use windows::Win32::System::SystemServices::GUID_SESSION_DISPLAY_STATUS;
use windows::Win32::UI::WindowsAndMessaging::{DEVICE_NOTIFY_CALLBACK, PBT_POWERSETTINGCHANGE};

/// `GUID_SESSION_DISPLAY_STATUS`: 0 is off, 1 on and 2 dimmed.
const OFF: u32 = 0;

static ASLEEP: AtomicBool = AtomicBool::new(false);
static SUBSCRIBE: Once = Once::new();

/// Whether the display is off. The first call subscribes; a system that refuses counts as awake.
pub(crate) fn asleep() -> bool {
    SUBSCRIBE.call_once(subscribe);
    ASLEEP.load(Ordering::Relaxed)
}

/// Windows reports the current state right after this and every change from then on, on a thread of its own. The
/// subscription lasts as long as the process.
fn subscribe() {
    let parameters = DEVICE_NOTIFY_SUBSCRIBE_PARAMETERS { Callback: Some(changed), Context: ptr::null_mut() };
    let mut registration = ptr::null_mut();
    // SAFETY: with `DEVICE_NOTIFY_CALLBACK` the recipient is a pointer to the parameters, which Windows copies during
    // the call. The callback is a plain function that touches only a static.
    let result = unsafe {
        PowerSettingRegisterNotification(
            &GUID_SESSION_DISPLAY_STATUS,
            DEVICE_NOTIFY_CALLBACK,
            HANDLE(ptr::from_ref(&parameters).cast_mut().cast()),
            &mut registration,
        )
    };
    if result != ERROR_SUCCESS {
        log::warn!("the display's power state is not known: error {}", result.0);
    }
}

unsafe extern "system" fn changed(_context: *const c_void, event: u32, setting: *const c_void) -> u32 {
    if event == PBT_POWERSETTINGCHANGE && !setting.is_null() {
        // SAFETY: for this event Windows passes a `POWERBROADCAST_SETTING` that lives through the call.
        let state = unsafe { display_state(setting.cast()) };
        if let Some(state) = state {
            ASLEEP.store(state == OFF, Ordering::Relaxed);
        }
    }
    ERROR_SUCCESS.0
}

/// The display state in a notification, if it is one about the display.
///
/// # Safety
/// `setting` must point to a power setting followed by the `DataLength` bytes it announces.
unsafe fn display_state(setting: *const POWERBROADCAST_SETTING) -> Option<u32> {
    // SAFETY: the caller vouches for the header.
    let header = unsafe { setting.read_unaligned() };
    if header.PowerSetting != GUID_SESSION_DISPLAY_STATUS || header.DataLength as usize != size_of::<u32>() {
        return None;
    }
    // SAFETY: the header announces four bytes of data at this place.
    Some(unsafe { (&raw const (*setting).Data).cast::<u32>().read_unaligned() })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[repr(C)]
    struct Message {
        guid: windows::core::GUID,
        length: u32,
        state: u32,
    }

    fn read(message: &Message) -> Option<u32> {
        // SAFETY: `Message` has the layout of a power setting with four bytes of data.
        unsafe { display_state(ptr::from_ref(message).cast()) }
    }

    #[test]
    fn reads_the_display_state_and_nothing_else() {
        let on = Message { guid: GUID_SESSION_DISPLAY_STATUS, length: 4, state: 1 };
        assert_eq!(read(&on), Some(1));
        assert_eq!(read(&Message { state: OFF, ..on }), Some(OFF));
        assert_eq!(read(&Message { guid: windows::core::GUID::zeroed(), length: 4, state: 0 }), None);
        assert_eq!(read(&Message { guid: GUID_SESSION_DISPLAY_STATUS, length: 1, state: 0 }), None);
    }

    #[test]
    fn windows_accepts_the_subscription() {
        let _ = asleep();
        assert!(SUBSCRIBE.is_completed());
    }
}
