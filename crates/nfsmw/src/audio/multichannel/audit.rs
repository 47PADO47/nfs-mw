//! Offline only. Compare the dry power before summation so simultaneous
//! copies of the same recording cannot mask a gain error in an individual voice.
use kira::Frame;
use std::cell::Cell;

thread_local! {
    static POWER:Cell<Option<f64>>=const {Cell::new(None)};
}

pub(super) fn start() {
    POWER.set(Some(0.));
}

pub(super) fn finish() -> f64 {
    POWER.take().unwrap()
}

pub(in crate::audio) fn voice(frames: &[Frame], mono: bool) {
    let Some(mut power) = POWER.get() else { return };
    for frame in frames {
        let left = f64::from(frame.left);
        let right = f64::from(frame.right);
        // The circular panner preserves the squared magnitude of this
        // signal. Stereo has already passed through the old pan envelope.
        power += match mono {
            true => ((left + right) * 0.5).powi(2),
            false => left * left + right * right,
        };
    }
    POWER.set(Some(power));
}
