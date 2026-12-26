//! The daylight orbit selected by career events and by cinematic lighting keys.
use super::{DayClock, WorldScene, sun_phase_limit};
use crate::scenes::world::nis::SceneLighting;

/// The clock's lighting as a scene found it.
#[derive(Clone, Copy, Debug)]
pub(super) struct BeforeScene {
    story_orbit: bool,
    sun_mode: crate::viewer::SunMode,
    phase: f64,
    direction: f64,
    rate: f32,
    overcast: Option<f32>,
    azimuth: f32,
}

impl DayClock {
    /// One authored lighting cue of a scene. Outside the career the scene only borrows the clock.
    fn apply_scene_lighting(&mut self, light: SceneLighting, career: bool) {
        if !career && self.before_scene.is_none() {
            self.before_scene = Some(BeforeScene {
                story_orbit: self.story_orbit,
                sun_mode: self.sun_mode,
                phase: self.phase,
                direction: self.direction,
                rate: self.rate,
                overcast: self.overcast,
                azimuth: self.azimuth,
            });
        }
        self.overcast = (light.overcast >= 0.0).then(|| light.overcast.clamp(0.0, 1.0));
        if self.manual_clock {
            return;
        }
        self.rate = light.rate;
        self.azimuth = light.azimuth;
        self.apply_orbit_phase(light.phase);
    }

    /// The scene releases the car: its cloud cover and held rate end. The career keeps the phase its story reached.
    fn end_scene_lighting(&mut self) {
        let Some(before) = self.before_scene.take() else { return self.clear_story_overcast() };
        self.story_orbit = before.story_orbit;
        self.sun_mode = before.sun_mode;
        self.phase = before.phase;
        self.direction = before.direction;
        self.rate = before.rate;
        self.overcast = before.overcast;
        self.azimuth = before.azimuth;
    }

    /// A loaded career first opens its safehouse before a driving world exists.
    /// Offline PC boots near phase 0.45 and initially moves toward dawn.
    pub(crate) fn initial_safehouse_clock() -> Self {
        let mut clock = Self::new(Default::default());
        clock.set_story_phase(0.45);
        clock.direction = -1.0;
        clock
    }

    /// The clock at `hour`, running on from there.
    pub(in crate::scenes::world) fn start_at(&mut self, hour: f32) {
        let now = self.environment();
        self.configure(crate::viewer::Environment { hour, sun_mode: crate::viewer::SunMode::CustomClock, ..now });
    }

    pub(crate) fn advance_in_menu(&mut self, dt: f32, frozen: bool) {
        self.update(dt, self.held || frozen);
    }

    pub(crate) fn set_story_phase(&mut self, phase: f32) {
        if phase.is_finite() && phase >= 0.0 {
            self.rate = 1.0;
            self.azimuth = self.cfg.sun_azimuth;
        }
        self.apply_orbit_phase(phase);
    }

    fn apply_orbit_phase(&mut self, phase: f32) {
        if self.manual_clock || !phase.is_finite() || phase < 0.0 {
            return;
        }
        let lo = sun_phase_limit(0);
        self.story_orbit = true;
        self.sun_mode = crate::viewer::SunMode::OriginalCycle;
        self.phase = f64::from(phase.clamp(lo, 1.0 - lo));
        if phase <= lo {
            self.direction = 1.0;
        }
        if phase >= 1.0 - lo {
            self.direction = -1.0;
        }
    }

    pub(in crate::scenes::world) fn has_story_overcast(&self) -> bool {
        self.overcast.is_some()
    }

    pub(crate) fn clear_story_overcast(&mut self) {
        self.overcast = None;
        self.rate = 1.0;
        self.azimuth = self.cfg.sun_azimuth;
    }
}
impl WorldScene {
    pub(in crate::scenes::world) fn set_story_phase(&mut self, phase: f32) {
        self.day.set_story_phase(phase);
        self.update_day(0.0, true);
        self.reflection_last = None;
    }

    pub(in crate::scenes::world) fn nis_lighting(&mut self, light: SceneLighting) {
        let career = self.career.handle.is_active();
        let before = self.day.has_story_overcast();
        self.day.apply_scene_lighting(light, career);
        self.city_weather.scene_cut |= before != self.day.has_story_overcast();
        self.update_day(0.0, true);
        self.reflection_last = None;
    }

    /// Called wherever a scene ends: played out, skipped or stopped.
    pub(in crate::scenes::world) fn end_nis_lighting(&mut self) {
        let before = self.day.has_story_overcast();
        self.day.end_scene_lighting();
        self.city_weather.scene_cut |= before != self.day.has_story_overcast();
        self.update_day(0.0, true);
        self.reflection_last = None;
    }

    pub(in crate::scenes::world) fn story_environment_sample(&self) -> serde_json::Value {
        serde_json::json!({"sun_phase": self.day.sun_phase(),"rate":self.day.rate,
            "azimuth":self.day.azimuth,"overcast":self.day.overcast,"cloud_intensity":self.visible_overcast(),
            "rain_target":self.rain.target(),"rain_intensity":self.rain.intensity()})
    }

    pub(in crate::scenes::world) fn visible_overcast(&self) -> f32 {
        if self.atmosphere.override_amount().is_some() {
            return self.atmosphere.intensity();
        }
        self.day.overcast.unwrap_or_else(|| self.atmosphere.intensity())
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::viewer::{Environment, SunMode};
    #[test]
    fn cold_safehouse_clock_moves_before_first_world_load() {
        let mut clock = DayClock::initial_safehouse_clock();
        clock.advance_in_menu(12.0, true);
        assert_eq!(clock.sun_phase(), 0.45);
        clock.advance_in_menu(12.0, false);
        assert!((clock.sun_phase() - 0.44).abs() < 1e-6);
    }

    const CUE: SceneLighting = SceneLighting { phase: 0.2, rate: 0.0, azimuth: 4.3, overcast: 0.1 };

    #[test]
    fn a_scene_outside_the_career_only_borrows_the_clock() {
        let mut day = DayClock::new(Default::default());
        let before = day.environment();
        day.apply_scene_lighting(CUE, false);
        day.apply_scene_lighting(SceneLighting { phase: 0.3, ..CUE }, false);
        assert_eq!((day.sun_phase(), day.overcast, day.rate), (0.3, Some(0.1), 0.0));
        day.end_scene_lighting();
        assert_eq!(day.environment(), before);
        assert_eq!((day.overcast, day.rate, day.azimuth), (None, 1.0, day.cfg.sun_azimuth));
    }

    #[test]
    fn a_career_scene_keeps_its_phase_and_ends_its_weather() {
        let mut day = DayClock::initial_safehouse_clock();
        day.apply_scene_lighting(CUE, true);
        day.end_scene_lighting();
        assert_eq!(day.sun_phase(), 0.2);
        assert_eq!((day.overcast, day.rate, day.azimuth), (None, 1.0, day.cfg.sun_azimuth));
    }

    #[test]
    fn the_full_cycle_takes_the_clock_until_the_story_asks_again() {
        let mut day = DayClock::initial_safehouse_clock();
        day.follow_custom_clock();
        assert_eq!(day.environment().sun_mode, SunMode::CustomClock);
        assert_eq!(day.hour(), DayClock::new(Default::default()).hour());
        day.set_story_phase(0.9);
        assert_eq!((day.environment().sun_mode, day.sun_phase()), (SunMode::OriginalCycle, 0.9));
    }

    #[test]
    fn repeated_sky_refreshes_respect_the_shot_then_resume_the_cycle() {
        let mut day = DayClock::new(Default::default());
        let hour = day.cycle_hour(true, false, None);
        assert!(hour.is_some());
        assert_eq!(day.cycle_hour(true, true, None), hour);
        assert_eq!(day.cycle_hour(true, true, Some(1.0)), None);
        assert!(day.sun_phase() > 0.9);
        day.apply_scene_lighting(CUE, true);
        for _ in 0..3 {
            assert_eq!(day.cycle_hour(true, true, Some(1.0)), None);
            day.advance(0.1);
            assert_eq!((day.sun_phase(), day.azimuth), (CUE.phase, CUE.azimuth));
        }
        day.end_scene_lighting();
        let shown = day.hour();
        assert_eq!(day.cycle_hour(true, false, None), Some(shown), "the light does not jump after the scene");
        assert_eq!(day.environment().sun_mode, SunMode::CustomClock);
        day.set_story_phase(0.9);
        assert_eq!(day.cycle_hour(true, false, None), Some(shown), "a race without a scene leaves the clock alone");
        day.configure(Environment { hour: 5.0, ..day.environment() });
        day.apply_scene_lighting(CUE, true);
        assert_eq!(day.cycle_hour(true, true, Some(1.0)), Some(5.0));
    }

    #[test]
    fn story_orbit_survives_weather_edits_but_yields_to_manual_time() {
        let mut day = DayClock::new(Default::default());
        day.set_story_phase(1.0);
        day.advance_in_menu(12.0, false);
        assert!((day.sun_phase() - (1.0 - sun_phase_limit(0) - 0.01)).abs() < 1e-5);
        let before = day.sun_phase();
        day.configure(day.environment());
        day.set_story_phase(-1.0);
        assert_eq!(day.sun_phase(), before);
        day.set_story_phase(0.5);
        assert_eq!(day.hour(), 12.0);
        let manual = Environment { sun_mode: SunMode::FixedPhase, sun_phase: 0.25, ..day.environment() };
        day.configure(manual);
        day.set_story_phase(1.0);
        assert_eq!(day.sun_phase(), 0.25);
    }
}
