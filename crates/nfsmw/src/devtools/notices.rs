//! The short notices over the game: what the trace recorder does, a testing heat that was stepped, and that testing options
//! are on. They stand where the HUD on screen has no part (`overlay.rs`), and all but the recorder's go by themselves.

use super::extra_options::Overlay;

/// How long the testing options are announced, seconds.
const TESTING_SECS: f64 = 6.0;
/// How long a notice takes to come and to go, seconds.
const COMES: f64 = 0.15;
const GOES: f64 = 0.35;

/// How a notice is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tone {
    Plain,
    Warn,
    Recording,
}

/// One notice.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Notice {
    pub text: String,
    pub tone: Tone,
    /// How much of it shows, 0 to 1.
    pub strength: f32,
}

/// How much shows of a notice that is up since `age` seconds and stays for `stays`; `None` once it is gone.
fn strength(age: f64, stays: f64) -> Option<f32> {
    (age <= stays).then(|| (age / COMES).min((stays - age) / GOES).clamp(0.0, 1.0) as f32)
}

/// The notices of the frame at `now`: the recorder's line and whether it records, then the ones `overlay` has up.
pub(super) fn all(trace: Option<(String, bool)>, overlay: &Overlay, now: f64) -> Vec<Notice> {
    let trace = trace.map(|(text, recording)| {
        let tone = match recording {
            true => Tone::Recording,
            false => Tone::Plain,
        };
        Notice { text, tone, strength: 1.0 }
    });
    let toast = overlay.toast.as_ref().and_then(|toast| {
        let strength = strength(now - toast.since, toast.stays)?;
        Some(Notice { text: toast.text.clone(), tone: Tone::Plain, strength })
    });
    let testing = overlay.testing_since.and_then(|since| {
        let strength = strength(now - since, TESTING_SECS)?;
        Some(Notice { text: "Testing options are on  F5".into(), tone: Tone::Warn, strength })
    });
    trace.into_iter().chain(toast).chain(testing).collect()
}

impl Overlay {
    /// Follows the testing options: the notice comes when the first one goes `on`, and again when the World panel, which
    /// shows them itself, closes with one on.
    pub(super) fn follow_testing(&mut self, on: bool, now: f64) {
        self.testing_since = match on && !self.open {
            true => self.testing_since.or(Some(now)),
            false => None,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn up(overlay: &mut Overlay, on: bool, now: f64) -> bool {
        overlay.follow_testing(on, now);
        !all(None, overlay, now).is_empty()
    }

    #[test]
    fn the_testing_notice_goes_after_a_few_seconds_and_does_not_come_back() {
        let mut overlay = Overlay::default();
        assert!(!up(&mut overlay, false, 1.0));
        assert!(up(&mut overlay, true, 2.0));
        assert!(up(&mut overlay, true, 7.9));
        assert!(!up(&mut overlay, true, 8.1));
        assert!(!up(&mut overlay, true, 500.0));
    }

    #[test]
    fn the_testing_notice_comes_again_when_the_panel_closes() {
        let mut overlay = Overlay::default();
        assert!(up(&mut overlay, true, 0.0));
        overlay.open = true;
        assert!(!up(&mut overlay, true, 20.0), "the panel shows the options itself");
        overlay.open = false;
        assert!(up(&mut overlay, true, 30.0));
        assert!(!up(&mut overlay, false, 31.0), "nothing is on any more");
    }

    #[test]
    fn a_notice_fades_in_and_out_and_a_recording_stays() {
        assert_eq!(strength(0.0, 6.0), Some(0.0));
        assert_eq!(strength(3.0, 6.0), Some(1.0));
        assert!(strength(5.9, 6.0).unwrap() < 0.5);
        assert_eq!(strength(6.1, 6.0), None);
        let notices = all(Some(("● Trace".into(), true)), &Overlay::default(), 1e6);
        assert_eq!(notices, [Notice { text: "● Trace".into(), tone: Tone::Recording, strength: 1.0 }]);
    }
}
