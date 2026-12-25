//! Whether the renderer asks the GPU for ray queries. That is decided once, when the device is made: a change takes a
//! new session.

use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};

/// Set to `1` or `0`, these overrule what the caller wants.
const VARIABLES: [&str; 2] = ["BLACKBOX_RT_REFLECTIONS", "BLACKBOX_RT_SHADOWS"];

static WANTED: AtomicBool = AtomicBool::new(false);
static STATE: AtomicU8 = AtomicU8::new(RaySession::Unsupported as u8);

/// What the running device can do with rays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u8)]
pub enum RaySession {
    /// The GPU or the graphics API has no ray queries, or no renderer runs yet.
    Unsupported,
    /// It has them, and this session was started without.
    Off,
    On,
}

/// Whether the next renderer is to have ray queries, where the GPU offers them.
pub fn want_rays(wanted: bool) {
    WANTED.store(wanted, Ordering::Relaxed);
}

/// What the renderer that was made last can do.
pub fn ray_session() -> RaySession {
    match STATE.load(Ordering::Relaxed) {
        2 => RaySession::On,
        1 => RaySession::Off,
        _ => RaySession::Unsupported,
    }
}

/// Whether to ask for ray queries on a GPU where they are `possible`. Notes the answer for [`ray_session`].
pub(crate) fn start(possible: bool) -> bool {
    let values = VARIABLES.map(|name| std::env::var(name).ok());
    let on = possible && asked(&values, WANTED.load(Ordering::Relaxed));
    let state = match (possible, on) {
        (false, _) => RaySession::Unsupported,
        (true, false) => RaySession::Off,
        (true, true) => RaySession::On,
    };
    STATE.store(state as u8, Ordering::Relaxed);
    on
}

fn asked(values: &[Option<String>], wanted: bool) -> bool {
    let set = |to: &str| values.iter().flatten().any(|value| value == to);
    set("1") || (wanted && !set("0"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_environment_overrules_what_the_settings_want() {
        let on = Some("1".to_owned());
        let off = Some("0".to_owned());
        assert!(!asked(&[None, None], false) && asked(&[None, None], true));
        assert!(asked(&[on.clone(), None], false) && asked(&[off.clone(), on], false));
        assert!(!asked(&[off, None], true));
    }
}
