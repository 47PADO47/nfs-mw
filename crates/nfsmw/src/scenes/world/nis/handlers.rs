//! What a NIS scene's events do: the flash and the overlay it puts over the frame, the phone call it makes, and the named
//! effect it plays. The events are decoded in `events.rs`. Each event is handled here or logged, as its doc says.
//! Spec: `docs/specs/nis-events.md` sections 2 and 6.

use blackbox_attrib::vlt_hash;
use blackbox_feng::fe_hash_upper;
use blackbox_particles::Frame;
use glam::{Mat4, Vec3};
use nfsmw_data::world::sequences::ObjectEffect;

use super::events::NisEvent;
use crate::scenes::world::WorldScene;
use crate::scenes::world::prop_effects::{Command, Source};
use crate::ui::TICKS_PER_SECOND;

/// The particle source a NIS scene's named effects play under. It is not a sequence object's id.
const NIS_EFFECT_SOURCE: u32 = 0x4E49_5345;

/// The overlay package whose messages fade the screen to black and back (`EndingNis03` sends it `15_OUT`).
pub const BLACK_FADE_PACKAGE: &str = "BLACK_FADE_OUT.fng";

/// Ticks the black over a scene's start takes to clear: the fade-out script of the install's `FadeScreen.fng`.
const OPENING_TICKS: f32 = 600.0;

/// What a NIS scene puts over the frame: a full-screen flash, a black fade, and the last overlay message it sent. They
/// end with the scene, except a fade that reached black: the screen stays black ([`NisScreen::take_held_black`]).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct NisScreen {
    flash: Option<Flash>,
    photo_age: Option<f32>,
    overlay: Option<Overlay>,
    fade: Option<Fade>,
    /// The black every scene opens under. It is no fade of the scene's own, so it is never held after one.
    opening: Option<Fade>,
    pulse: Option<PanelPulse>,
    /// The scene ended black, and the world has not taken the black over yet.
    held_black: bool,
    /// The scene switched the motion blur off (`ENISMotionBlur` 0); the original's flag is on outside scenes.
    blur_off: bool,
    road_noise_off: bool,
}

/// Short scripts of the black fade package, in its original tick units.
#[derive(Debug, Clone, PartialEq)]
struct PanelPulse {
    white: bool,
    fade_in: bool,
    ticks: f32,
}

impl PanelPulse {
    fn new(message: &str) -> Option<Self> {
        let (white, fade_in) = match message.to_ascii_uppercase().as_str() {
            "FLASH" => (false, true),
            "WHITE_FLASH" => (true, true),
            "FADE_FROM_WHITE_3SEC" => (true, false),
            _ => return None,
        };
        Some(Self { white, fade_in, ticks: 0.0 })
    }

    fn alpha(&self) -> f32 {
        if !self.fade_in {
            return (1.0 - self.ticks / 3600.0).max(0.0);
        }
        let rise = self.ticks / 120.0;
        let fall = (480.0 - self.ticks) / 300.0;
        rise.min(fall).clamp(0.0, 1.0)
    }
}

/// A fade of the black panel of [`BLACK_FADE_PACKAGE`]: its opacity goes from `from` to `to` over `length` seconds.
#[derive(Debug, Clone, PartialEq)]
struct Fade {
    from: f32,
    to: f32,
    length: f32,
    elapsed: f32,
}

impl Fade {
    fn alpha(&self) -> f32 {
        let done = (self.elapsed / self.length).clamp(0.0, 1.0);
        self.from + (self.to - self.from) * done
    }
}

/// The fade a message of [`BLACK_FADE_PACKAGE`] starts: the black panel's opacity at the start and at the end, and the
/// seconds it takes. From install data: each message starts one script of the package's panel, whose colour track runs
/// the alpha from 0 to 255 (`_OUT`) or from 255 to 0 (`_IN`) over 300 (`15_`) or 600 (`30_`) ticks
/// (`nfsmw dump-screen BLACK_FADE_OUT.fng`). `None` for any other message.
pub fn black_fade(message: &str) -> Option<(f32, f32, f32)> {
    let (from, to, ticks) = match message.to_ascii_uppercase().as_str() {
        "15_OUT" => (0.0, 1.0, 300.0),
        "15_IN" => (1.0, 0.0, 300.0),
        "30_OUT" => (0.0, 1.0, 600.0),
        "30_IN" => (1.0, 0.0, 600.0),
        _ => return None,
    };
    Some((from, to, ticks / TICKS_PER_SECOND))
}

#[derive(Debug, Clone, PartialEq)]
struct Flash {
    length: f32,
    elapsed: f32,
}

#[derive(Debug, Clone, PartialEq)]
struct Overlay {
    package: String,
    message: String,
    /// Counts the scene's overlay events, so the HUD posts each one to its package once.
    serial: u32,
}

impl NisScreen {
    /// `ENISScreenFlash`: a white flash that fades over `length` seconds. A length that is not positive shows nothing.
    pub fn start_flash(&mut self, length: f32) {
        if length.is_nan() || length <= 0.0 {
            return;
        }
        self.flash = Some(Flash { length, elapsed: 0.0 });
    }

    /// `ENISOverlayMessage`: the message the scene sends to an overlay package, kept until the next overlay event or the
    /// end of the scene. The event shows nothing itself: the original only queues the message to the package, which the
    /// arrest camera has put up (`docs/specs/busted-sequence.md` section 6.1).
    pub fn show_overlay(&mut self, package: String, message: String) {
        let fade = black_fade(&message).filter(|_| package.eq_ignore_ascii_case(BLACK_FADE_PACKAGE));
        if let Some((from, to, length)) = fade {
            self.pulse = None;
            self.fade = Some(Fade { from, to, length, elapsed: 0.0 });
        }
        if package.eq_ignore_ascii_case(BLACK_FADE_PACKAGE)
            && let Some(pulse) = PanelPulse::new(&message)
        {
            self.fade = None;
            self.pulse = Some(pulse);
        }
        let serial = self.overlay.as_ref().map_or(0, |overlay| overlay.serial.wrapping_add(1));
        self.overlay = Some(Overlay { package, message, serial });
    }

    /// `ENISMotionBlur`: the frame's motion blur on or off for the rest of the scene.
    pub fn set_motion_blur(&mut self, on: bool) {
        self.blur_off = !on;
    }

    /// A road-noise cue gates only the road loops, including when a movie ends.
    pub fn road_noise_off(&self) -> bool {
        self.road_noise_off
    }

    /// Whether the scene has switched the motion blur off.
    pub fn motion_blur_off(&self) -> bool {
        self.blur_off
    }

    /// Runs `dt` seconds of scene time: the flash fades, and it ends when its length has passed.
    pub fn advance(&mut self, dt: f32) {
        if let Some(age) = &mut self.photo_age {
            *age += dt.max(0.0);
        }
        if let Some(pulse) = self.pulse.as_mut() {
            pulse.ticks += dt.max(0.0) * TICKS_PER_SECOND;
        }
        for fade in [&mut self.fade, &mut self.opening].into_iter().flatten() {
            fade.elapsed += dt.max(0.0);
        }
        let Some(flash) = self.flash.as_mut() else { return };
        flash.elapsed += dt.max(0.0);
        if flash.elapsed >= flash.length {
            self.flash = None;
        }
    }

    fn camera_photo(&mut self, racers: usize) {
        if racers == 2 {
            self.photo_age = Some(0.0);
        }
    }

    pub fn photo_age(&self) -> Option<f32> {
        self.photo_age
    }

    /// The flash's white now: 1 at its start, falling to 0 at its end. `None` when no flash shows.
    pub fn flash_alpha(&self) -> Option<f32> {
        let flash = self.flash.as_ref()?;
        Some((1.0 - flash.elapsed / flash.length).clamp(0.0, 1.0))
    }

    /// The last overlay event, as its package and its message. `None` before the scene sends one.
    #[cfg(test)]
    pub fn overlay(&self) -> Option<(&str, &str)> {
        self.overlay.as_ref().map(|overlay| (overlay.package.as_str(), overlay.message.as_str()))
    }

    /// The last overlay event when it went to `package` (any case): the message's FEng hash and the event's serial, for
    /// the HUD to post to its copy of the package once per event.
    pub fn overlay_cue(&self, package: &str) -> Option<(u32, u32)> {
        let overlay = self.overlay.as_ref().filter(|overlay| overlay.package.eq_ignore_ascii_case(package))?;
        Some((fe_hash_upper(&overlay.message), overlay.serial))
    }

    /// Puts the screen in black for a scene that starts. The black holds while the scene's clock stands (its settle), and
    /// opens over the first [`OPENING_TICKS`] of its clock, so the pose that waits for the clock is never seen.
    pub fn open_from_black(&mut self) {
        let length = OPENING_TICKS / TICKS_PER_SECOND;
        self.opening = Some(Fade { from: 1.0, to: 0.0, length, elapsed: 0.0 });
    }

    /// The black's opacity now, 0 when no fade runs.
    pub fn black_alpha(&self) -> f32 {
        // Two panels of the package open together, one over the other, so the picture comes up slowly first.
        let seen = self.opening.as_ref().map_or(1.0, |fade| (1.0 - fade.alpha()).powi(2));
        self.scene_black().max(1.0 - seen)
    }

    /// The black of the scene's own fade.
    fn scene_black(&self) -> f32 {
        self.fade.as_ref().map_or(0.0, Fade::alpha)
    }

    /// Whether a flash or a black fade shows, so [`Self::draw`] puts something over the frame. The other overlay packages
    /// are the HUD's.
    pub fn is_showing(&self) -> bool {
        self.flash.is_some() || self.black_alpha() > 0.0 || self.pulse.as_ref().is_some_and(|p| p.alpha() > 0.0)
    }

    /// Clears the flash, the fade and the overlay: a new scene starts.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The scene has ended: everything clears, and a fade that had reached black is held for the world to take.
    pub fn end(&mut self) {
        let black = self.scene_black() >= 1.0;
        *self = Self { held_black: black, ..Self::default() };
    }

    /// Whether the scene that ended left the screen black, once.
    pub fn take_held_black(&mut self) -> bool {
        std::mem::take(&mut self.held_black)
    }

    /// Draws the flash over the frame.
    pub fn draw(&self, ctx: &egui::Context) {
        if !self.is_showing() {
            return;
        }
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("nis_screen")));
        let black = self.black_alpha();
        if black > 0.0 {
            painter.rect_filled(screen, 0.0, egui::Color32::from_black_alpha((black * 255.0).round() as u8));
        }
        if let Some(pulse) = &self.pulse {
            let alpha = (255.0 * pulse.alpha()).round() as u8;
            let colour = match pulse.white {
                true => egui::Color32::from_white_alpha(alpha),
                false => egui::Color32::from_black_alpha(alpha),
            };
            painter.rect_filled(screen, 0.0, colour);
        }
        if let Some(alpha) = self.flash_alpha() {
            painter.rect_filled(screen, 0.0, egui::Color32::from_white_alpha((alpha * 255.0) as u8));
        }
    }
}

/// What the world does for an event, once the screen has taken its part.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Request {
    /// Queue the phone call or message `id` through the career phone.
    Call(u32),
    DDaySpeech,
    Rain(f32),
    Lighting(super::SceneLighting),
    /// Play a named effect at a point of the scene.
    Effect(EffectRequest),
    Geometry(String, bool),
    Object(u32, nfsmw_data::world::sequences::WorldEvent),
    PhotoPulse,
    /// End every particle effect now.
    StopEffects,
}

/// A named effect at a point of the scene (scene space), with its magnitude vector.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct EffectRequest {
    pub name: String,
    pub position: [f32; 3],
    pub magnitude: [f32; 3],
}

/// Applies one NIS event to the screen and returns what the world must still do. The events the player does not act
/// on yet (characters, freezes, lights, camera shake) are logged and return nothing.
pub(super) fn dispatch(event: NisEvent, screen: &mut NisScreen) -> Option<Request> {
    match event {
        NisEvent::CellCall(id) => Some(Request::Call(id)),
        NisEvent::ScreenFlash { length } => {
            screen.start_flash(length);
            None
        }
        NisEvent::Overlay { package, message } => {
            log::debug!("NIS overlay {package}: {message}");
            screen.show_overlay(package, message);
            None
        }
        NisEvent::HideCharacter { name, show } => {
            log::debug!("NIS character {name}: show {show}; characters are not drawn yet");
            None
        }
        NisEvent::Freeze(on) => {
            log::debug!("NIS freeze {on}: not applied yet");
            None
        }
        NisEvent::CopLights(on) => {
            log::debug!("NIS cop lights {on}: not applied to the cars yet");
            None
        }
        NisEvent::PlayEffect { name, position, magnitude } => {
            Some(Request::Effect(EffectRequest { name, position, magnitude }))
        }
        NisEvent::MotionBlur(on) => {
            screen.set_motion_blur(on);
            None
        }
        NisEvent::Rain(amount) => Some(Request::Rain(amount)),
        NisEvent::TimeOfDay(light) => Some(Request::Lighting(light)),
        NisEvent::StopEffects => Some(Request::StopEffects),
        NisEvent::AeroDynamics(factor) => {
            log::debug!("NIS aerodynamics {factor}: the scene's free cars have no downforce of their own here");
            None
        }
        NisEvent::Geometry { name, enabled } => Some(Request::Geometry(name, enabled)),
        NisEvent::Object { system, cue } => Some(Request::Object(system, cue)),
        NisEvent::PhotoFinish => Some(Request::PhotoPulse),
        NisEvent::DDaySpeech => Some(Request::DDaySpeech),
        NisEvent::RoadNoise(off) => {
            screen.road_noise_off = off;
            None
        }
        NisEvent::Inert(name) => {
            log::debug!("NIS {name}: the original does nothing with it");
            None
        }
        NisEvent::Car { .. } | NisEvent::Other(_) => None,
    }
}

impl WorldScene {
    /// Applies the events a NIS scene fired this frame, in order.
    pub(in crate::scenes::world) fn apply_nis_events(&mut self, events: Vec<NisEvent>) {
        for event in events {
            match dispatch(event, self.nis.screen_mut()) {
                Some(Request::DDaySpeech) => crate::audio::nis::note_dday_speech(),
                Some(Request::Object(system, cue)) => self.nis.object_cues.push((system, cue)),
                Some(Request::Geometry(name, enabled)) => {
                    let Some(group) = self.scenery_groups.named(&name).map(|g| g.number) else { continue };
                    self.nis.group_states.entry(group).or_insert_with(|| self.scenery_groups.state(group));
                    self.switch_scenery_group(group, enabled.then_some(false));
                }
                Some(Request::PhotoPulse) => {
                    if let Some(race) = &self.race {
                        self.nis.screen_mut().camera_photo(race.plan.len());
                    }
                }
                Some(Request::Rain(amount)) => self.rain.set_nis_override(amount),
                Some(Request::Lighting(light)) => {
                    // On PC the opening keeps the race's evening sun across all six cuts (time-of-day.md).
                    if self.nis.playing_name().is_some_and(|name| name.eq_ignore_ascii_case("IntroNisDD")) {
                        continue;
                    }
                    self.nis_lighting(light);
                    if crate::parity::career_trace::enabled() {
                        crate::parity::career_trace::record(
                            "nis_lighting",
                            serde_json::json!({
                                "scene":self.nis.playing_name(),"scene_time":self.nis.scene_time(),
                                "environment":self.story_environment_sample()
                            }),
                        );
                    }
                }
                Some(Request::Call(id)) => self.career.phone.call(id),
                Some(Request::Effect(effect)) => self.play_nis_effect(effect),
                Some(Request::StopEffects) => self.object_fx.request([Command::KillAll]),
                None => {}
            }
        }
    }

    /// Plays a NIS scene's named effect at its point, under the scene: it stops when the scene ends, because its owner
    /// is the scene's.
    fn play_nis_effect(&mut self, effect: EffectRequest) {
        if effect.name.is_empty() {
            log::debug!("NIS effect with no name is skipped");
            return;
        }
        let (Some(anchor), Some(owner)) = (self.nis.anchor(), self.nis.effect_owner()) else { return };
        let at = anchor.to_render(effect.position);
        log::debug!("NIS effect {} at {at:?}, magnitude {:?}", effect.name, effect.magnitude);
        let source = Source {
            id: NIS_EFFECT_SOURCE,
            owner,
            effect: ObjectEffect {
                name_tag: 0,
                effect: vlt_hash(&effect.name),
                position: 0,
                intensity: 1.0,
                instance: 0,
                tracking: false,
                allow_hidden_spawn: true,
            },
            frame: Frame { to_world: Mat4::from_translation(at), inherit_velocity: Vec3::ZERO, intensity: 1.0 },
        };
        self.object_fx.request([Command::Play(source)]);
    }
}

#[cfg(test)]
#[path = "handlers_tests.rs"]
mod tests;
