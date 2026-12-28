//! What the contextual layouts remember from frame to frame: the mode clock, the discovery chips, and the moments a value of the race or the chase changed (a place, a heat level, a countdown step, a
//! banner line), for one-shot pulses and fades.
//!
//! The components are rebuilt every frame (`hud_component`), so the memory lives in a cell the feed cell carries
//! ([`LayoutMemory`]). It advances once per frame: the first component to read it on a new frame clock moves it on, the
//! others read the same [`Frame`]. Everything here is plain data with the clock passed in, so it is tested without
//! rendering.

use std::sync::{Arc, Mutex, PoisonError};

use super::calls::{self, Calls as TopCalls};
use super::camera_card::{self, Shot};
use super::drag::calls::Calls;
use super::feed::CustomFeed;
use super::free_roam::discovery::{Chip, Discovery};
use super::mode::{HudMode, ModeClock, resolve};
use super::pursuit::backup::Backup;
use super::pursuit::goal_track::Goals;
use super::pursuit::parting::Parting;
use super::pursuit::takedown::{self, Hit};
use super::radar::{Detector, arcs_of};
use super::speedbreaker;
use super::tokens::Motion;
use crate::hud::{Count, HudState, NavMarker, PursuitPhase};

/// A value and when it last changed, with the value it changed from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mark<T> {
    pub value: T,
    /// Elapsed seconds when `value` came.
    pub since: f32,
    /// The value before it; `None` when it is the first one seen.
    pub previous: Option<T>,
}

/// The mark after a frame whose value is `value` at `now`. No value forgets the mark, so a value that comes back is a
/// first one again.
pub fn mark<T: PartialEq + Copy>(old: Option<Mark<T>>, value: Option<T>, now: f32) -> Option<Mark<T>> {
    let value = value?;
    let Some(old) = old else { return Some(Mark { value, since: now, previous: None }) };
    if old.value == value {
        return Some(old);
    }
    Some(Mark { value, since: now, previous: Some(old.value) })
}

/// The moments the race and the chase changed.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Marks {
    /// The player's place in the race.
    pub place: Option<Mark<u32>>,
    /// The chase's heat level, while a chase runs.
    pub heat: Option<Mark<u32>>,
    /// The running chase's cost to the state.
    pub cost: Option<Mark<u32>>,
    /// The countdown step.
    pub count: Option<Mark<Count>>,
    /// When the `GO` went, elapsed seconds.
    pub go_gone: Option<f32>,
    /// The bounty the last chase earned, as last seen while it ran: kept after it ends for the escape card (the world
    /// banks it then), replaced by the next chase's.
    pub chase_bounty: Option<u32>,
    /// The milestones the running chase counts for.
    pub goals: Goals,
    /// The shifts of a drag race.
    pub calls: Calls,
    /// Whether the chase shows its cooldown bar, while one runs.
    pub cooling: Option<Mark<bool>>,
    /// The backup the police called.
    pub backup: Backup,
    /// The takedown whose card is up.
    pub takedown: Option<Hit>,
    /// The last speed camera the player drove past.
    pub shot: Option<Shot>,
    /// The cop cars wrecked in the running chase.
    pub wrecked: Option<Mark<u32>>,
    /// Whether the phone tells of a message that has just arrived.
    pub letter: Option<Mark<bool>>,
    /// What the police detector does.
    pub radar: Option<Mark<Detector>>,
    /// How many arcs it shows; `None` while it sees nothing.
    pub radar_arcs: Option<Mark<u8>>,
}

impl Marks {
    fn update(&mut self, hud: &HudState, now: f32) {
        self.place = mark(self.place, hud.race.map(|race| race.place), now);
        self.heat = mark(self.heat, heat_level(hud), now);
        let cost = heat_level(hud).filter(|_| !hud.score_hidden).map(|_| hud.police_intel.cost_to_state);
        self.cost = mark(self.cost, cost, now);
        let count = hud.race.and_then(|race| race.count);
        if count.is_none() && self.count.is_some_and(|mark| mark.value == Count::Go) {
            self.go_gone = Some(now);
        }
        self.count = mark(self.count, count, now);
        self.calls.update(hud, now);
        self.cooling = mark(self.cooling, hud.pursuit.map(|chase| chase.cooldown_shown()), now);
        self.backup.update(hud, now);
        self.takedown = takedown::hit(self.takedown, hud.message.as_ref(), now);
        self.shot = camera_card::shot(self.shot, hud, now);
        self.wrecked = mark(self.wrecked, hud.pursuit.map(|chase| chase.cops_destroyed), now);
        self.letter = mark(self.letter, Some(hud.context.message_arrived), now);
        self.radar = mark(self.radar, Some(Detector::of(hud)), now);
        self.radar_arcs = mark(self.radar_arcs, arcs_of(hud), now);
        self.goals.update(hud.milestone_board.as_ref(), now);
        self.chase_bounty = hud.context.chase_bounty.or(self.chase_bounty);
    }
}

/// The chase's heat level, the game's whole multiplier (1 and up), while a chase runs.
pub fn heat_level(hud: &HudState) -> Option<u32> {
    let running = matches!(hud.pursuit_phase, PursuitPhase::Active | PursuitPhase::Search | PursuitPhase::Cooldown);
    if !running || hud.vehicle_heat < 1.0 || !hud.vehicle_heat.is_finite() {
        return None;
    }
    Some(hud.vehicle_heat.floor() as u32)
}

/// What the layouts read on one frame.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Frame {
    /// The frame clock, elapsed seconds.
    pub now: f32,
    pub clock: ModeClock,
    /// The discovery chips up, staying or leaving.
    pub chips: Vec<Chip>,
    pub marks: Marks,
    /// How far the Speedbreaker's bar has taken the HUD's place, 0 to 1.
    pub breaker: f32,
}

impl Frame {
    pub fn mode(&self) -> HudMode {
        self.clock.mode()
    }

    /// The opacity of an element that shows in the modes `shows` accepts, crossfading over `motion.mode_change`.
    pub fn opacity(&self, shows: impl Fn(HudMode) -> bool, motion: &Motion) -> f32 {
        self.clock.opacity(shows, self.now, motion.mode_change)
    }

    /// Seconds since `since`, never negative.
    pub fn age(&self, since: f32) -> f32 {
        (self.now - since).max(0.0)
    }
}

/// The memory itself.
#[derive(Debug, Default)]
pub struct Memory {
    /// The frame clock it last advanced on.
    stamp: Option<f32>,
    clock: ModeClock,
    discovery: Discovery,
    marks: Marks,
    breaker: f32,
}

impl Memory {
    /// Moves on to the frame `feed`, once per frame clock; `false` when it is there already.
    pub fn advance(&mut self, feed: &CustomFeed) -> bool {
        let now = feed.elapsed_s;
        if self.stamp == Some(now) {
            return false;
        }
        self.stamp = Some(now);
        let hud = &*feed.hud;
        self.breaker = speedbreaker::step(self.breaker, hud.visible && hud.speedbreaker_active, feed.delta_s);
        let mode = resolve(hud);
        // Back in free roam nothing of a race or a chase is kept: a restarted race starts its strip afresh.
        if self.clock.update(mode, now) && mode == HudMode::FreeRoam {
            self.marks = Marks::default();
        }
        self.marks.update(hud, now);
        let markers: &[NavMarker] = match mode {
            HudMode::FreeRoam => hud.markers.as_slice(),
            _ => &[],
        };
        let reached = hud.context.entry.is_some();
        let fade_out = Motion::for_settings(&feed.settings).fade_out;
        self.discovery.update(markers, hud.context.player, reached, now, fade_out);
        true
    }

    /// What the layouts read on the frame it last advanced to, `now`.
    pub fn frame(&self, now: f32) -> Frame {
        let chips = self.discovery.chips().to_vec();
        Frame { now, clock: self.clock, chips, marks: self.marks, breaker: self.breaker }
    }
}

/// The shared memory cell. Clones share one memory.
#[derive(Clone, Debug, Default)]
pub struct LayoutMemory {
    memory: Arc<Mutex<Memory>>,
    parting: Arc<Mutex<Parting>>,
    calls: Arc<Mutex<TopCalls>>,
}

impl LayoutMemory {
    /// The layouts' frame for `feed`, advancing the memory if this is a new frame.
    pub fn frame(&self, feed: &CustomFeed) -> Frame {
        let mut memory = self.memory.lock().unwrap_or_else(PoisonError::into_inner);
        if memory.advance(feed) {
            self.calls(|top| top.follow(calls::lines(feed), feed.elapsed_s));
        }
        memory.frame(feed.elapsed_s)
    }

    /// The calls at the top centre, for `use_it`.
    pub fn calls<T>(&self, use_it: impl FnOnce(&mut TopCalls) -> T) -> T {
        use_it(&mut self.calls.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// What the pursuit panel left behind, for `use_it`.
    pub fn parting<T>(&self, use_it: impl FnOnce(&mut Parting) -> T) -> T {
        use_it(&mut self.parting.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

#[cfg(test)]
#[path = "memory_tests.rs"]
mod tests;
