//! What one showing of the police camera remembers from frame to frame: when it came up, its news line and its last flash.
//! The components are rebuilt every frame, so it lives in a cell the feed cell carries. It starts afresh each time the
//! scene puts the camera up ([`CameraCell::end`]), as the original loads its package anew.

use std::sync::{Arc, Mutex, PoisonError};

use blackbox_feng::fe_hash_upper;

use crate::hud::HudState;

/// The message with which a scene fires the camera flash.
const FLASH_CUE: &str = "FLASHTRIGGER";

/// The camera on one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shot {
    /// Seconds since it came up.
    pub age: f32,
    /// The scene is an arrest, not another one the police filmed.
    pub arrest: bool,
    /// The news line, in the current language.
    pub line: Option<String>,
    /// Seconds since the last flash.
    pub flash: Option<f32>,
}

/// One showing.
#[derive(Clone, Debug, Default)]
struct Camera {
    /// Elapsed seconds when it came up; `None` while it is down.
    since: Option<f32>,
    line: Option<String>,
    /// The serial of the last message taken from the scene, and when a flash was one.
    cued: Option<u32>,
    flashed: Option<f32>,
}

impl Camera {
    /// Takes the frame `hud` at `now`: `None` while no camera is up. Each message of the scene counts once.
    fn step(&mut self, hud: &HudState, now: f32) -> Option<Shot> {
        if !hud.busted_overlay {
            *self = Self::default();
            return None;
        }
        let since = *self.since.get_or_insert(now);
        // The line is the chase's as the arrest closes it, so it is written once.
        self.line = self.line.take().or_else(|| line_of(hud));
        if let Some((message, serial)) = hud.busted_overlay_cue.filter(|(_, serial)| self.cued != Some(*serial)) {
            self.cued = Some(serial);
            if message == fe_hash_upper(FLASH_CUE) {
                self.flashed = Some(now);
            }
        }
        Some(Shot {
            age: (now - since).max(0.0),
            arrest: hud.busted_overlay_text.is_none(),
            line: self.line.clone(),
            flash: self.flashed.map(|at| (now - at).max(0.0)),
        })
    }
}

/// The news line of the frame `hud`: the scene's own, or the arrest's from its chase, where the language has one.
fn line_of(hud: &HudState) -> Option<String> {
    if let Some(label) = hud.busted_overlay_text {
        return crate::i18n::game(label);
    }
    let chase = hud.busted_summary?;
    crate::i18n::game(chase.label()).map(|template| chase.text(&template))
}

/// The shared memory cell. Clones share one memory.
#[derive(Clone, Debug, Default)]
pub struct CameraCell {
    camera: Arc<Mutex<Camera>>,
}

impl CameraCell {
    /// The camera on the frame `hud` at `now`, or `None` while it is down.
    pub fn step(&self, hud: &HudState, now: f32) -> Option<Shot> {
        self.camera.lock().unwrap_or_else(PoisonError::into_inner).step(hud, now)
    }

    /// Ends the showing: the camera is down on a frame that draws no HUD at all.
    pub fn end(&self) {
        *self.camera.lock().unwrap_or_else(PoisonError::into_inner) = Camera::default();
    }
}
