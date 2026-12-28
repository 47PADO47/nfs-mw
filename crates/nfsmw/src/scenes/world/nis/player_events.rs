//! Scene-clock event dispatch, including the ICE camera's cut tags.

use super::{NisEvent, Playing, camera};

impl Playing {
    /// Capture the controls and animation at each completed physics tick. The last
    /// part of a frame can fire events too, but cannot change a tick already run.
    pub(super) fn advance_events(&mut self, before: f32) -> Vec<NisEvent> {
        let end = self.run.elapsed();
        if !self.name.eq_ignore_ascii_case("IntroNisDD") {
            return self.dispatch(before, end);
        }
        let mut fired = Vec::new();
        let mut cursor = before;
        self.memory.ticks.clear();
        let ticks = |seconds: f32| (f64::from(seconds) * 60.0) as u32;
        self.memory.tick_alpha = (f64::from(end) * 60.0).fract() as f32;
        for tick in ticks(before) + 1..=ticks(end) {
            let time = tick as f32 / 60.0;
            fired.extend(self.dispatch(cursor, time));
            cursor = time;
            self.memory.ticks.push((self.run.clock().start_secs() + time, self.motion));
        }
        if cursor < end || before == end {
            fired.extend(self.dispatch(cursor, end));
        }
        fired
    }

    fn dispatch(&mut self, before: f32, now: f32) -> Vec<NisEvent> {
        let step = now - before;
        let mut events = self.fire(step, self.run.clock().start_secs() + now);
        events.retain(|event| {
            let NisEvent::Car { system, event } = *event else { return true };
            // Events for an empty channel have no effect.
            if let Some(slot) = super::super::car_events::slot_of(system).filter(|&slot| self.has_car(slot)) {
                match self.name.eq_ignore_ascii_case("IntroNisDD") {
                    true => self.motion[slot].apply_opening(event, now),
                    false => self.motion[slot].apply(event, now),
                }
            }
            false
        });
        for motion in &mut self.motion {
            motion.advance_rev(step);
        }
        events
    }

    fn fire(&mut self, step: f32, time: f32) -> Vec<NisEvent> {
        let Some(events) = self.events.as_mut() else { return Vec::new() };
        let key = self.camera.as_ref().and_then(|track| track.key_index(camera::track_fraction(track, time)));
        if key.is_some() && self.camera_key.is_none() {
            events.camera_cut(0);
            self.camera_key = Some(0);
        }
        let mut fired = events.advance(step);
        if let Some(key) = key.filter(|&index| Some(index) != self.camera_key) {
            events.camera_cut(key);
            fired.extend(events.advance(0.0));
            self.camera_key = Some(key);
        }
        fired
    }
}
