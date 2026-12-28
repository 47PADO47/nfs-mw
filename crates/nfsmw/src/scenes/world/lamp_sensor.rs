//! Visibility-based switching for the enhanced day/night cycle. Timers use simulated seconds.
use crate::audio::environment_context::EnvironmentMap;
use glam::Vec3;

#[derive(Default, Debug)]
pub(super) struct LampSensor {
    pub(super) applied: Option<bool>,
    pub(super) optics: crate::garage::vehicle_lighting::Optics,
    level: f32,
    check_in: f32,
    enclosed: bool,
    weather_hold: f32,
}

impl LampSensor {
    pub(super) fn blend(&self, switched: bool) -> Option<f32> {
        (self.applied == Some(switched)).then_some(self.level)
    }

    pub(super) fn manual(&mut self, switched: bool) {
        self.level = f32::from(switched);
    }

    pub(super) fn update(
        &mut self,
        night: Option<f32>,
        rain: f32,
        dt: f32,
        bias: f32,
        enclosed: impl FnOnce() -> bool,
    ) -> Option<bool> {
        let Some(night) = night else {
            *self = Self::default();
            return None;
        };
        let dt = dt.max(0.0);
        self.check_in -= dt;
        if self.check_in <= 0.0 {
            self.enclosed = enclosed();
            self.check_in = 0.20 + bias;
        }
        let was_on = self.applied == Some(true);
        let rain_threshold = if was_on { 0.12 } else { 0.30 };
        if self.enclosed || rain > rain_threshold {
            self.weather_hold = 5.0;
        } else {
            self.weather_hold = (self.weather_hold - dt).max(0.0);
        }
        let twilight = if was_on { 0.08 } else { 0.23 };
        let on = self.weather_hold > 0.0 || night >= twilight + bias;
        let target = f32::from(on);
        let step = dt / 0.38;
        self.level = match self.applied {
            None => target,
            Some(_) => self.level + (target - self.level).clamp(-step, step),
        };
        if self.applied == Some(on) {
            return None;
        }
        self.applied = Some(on);
        Some(on)
    }
}

pub(super) fn enclosed(map: Option<&EnvironmentMap>, physics_position: Vec3) -> bool {
    map.is_some_and(|map| {
        let zone = map.at(physics_position);
        zone.tunnel || zone.garage
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn twilight_staggers_but_rain_fades_both_cars_without_waiting_for_dusk() {
        let mut early = LampSensor::default();
        let mut late = LampSensor::default();
        for (sensor, bias) in [(&mut early, -0.05), (&mut late, 0.05)] {
            sensor.update(Some(0.0), 0.0, 0.1, bias, || false);
            sensor.update(Some(0.23), 0.0, 0.1, bias, || false);
        }
        assert!(early.blend(true).is_some_and(|level| (0.0..1.0).contains(&level)));
        assert_eq!(late.blend(false), Some(0.0));
        assert_eq!(late.update(Some(0.23), 0.7, 0.1, 0.05, || false), Some(true));
        assert!(late.level > 0.0 && late.level < 1.0);
        late.manual(false);
        assert!(late.blend(false).is_none());
        assert_eq!(late.update(Some(0.23), 0.0, 4.0, 0.05, || false), None);
    }

    #[test]
    fn visibility_switches_once_and_holds_after_rain_or_a_tunnel() {
        let mut s = LampSensor::default();
        let mut tick = |night, rain, inside, dt| s.update(Some(night), rain, dt, 0.0, || inside);
        assert_eq!(tick(0.0, 0.0, false, 0.0), Some(false));
        assert_eq!(tick(0.25, 0.0, false, 1.0), Some(true));
        assert_eq!(tick(0.16, 0.0, false, 1.0), None);
        assert_eq!(tick(0.06, 0.0, false, 1.0), Some(false));
        assert_eq!(tick(0.0, 0.0, true, 1.0), Some(true));
        assert_eq!(tick(0.0, 0.0, false, 2.0), None);
        assert_eq!(tick(0.0, 0.0, false, 3.0), Some(false));
        assert_eq!(tick(0.0, 0.4, false, 1.0), Some(true));
        assert_eq!(tick(0.0, 0.18, false, 6.0), None);
        assert_eq!(tick(0.0, 0.0, false, 5.0), Some(false));
        assert_eq!(s.update(None, 0.0, 1.0, 0.0, || false), None);
        assert_eq!(s.applied, None);
    }
}
