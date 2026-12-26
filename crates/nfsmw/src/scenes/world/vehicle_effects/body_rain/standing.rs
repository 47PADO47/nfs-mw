//! The water that stands on a car: it gathers within seconds, runs back in the wind and dries off afterwards.
use blackbox_gfx::SurfaceWater;

/// Seconds in the heaviest rain until most of a dry car is covered.
const SOAK: f32 = 2.2;
/// Seconds until a soaked car that stands still is dry, and how much one metre per second of wind adds to that pace.
const DRY: f32 = 55.0;
const WIND_DRIES: f32 = 0.07;
/// Below this speed, in metres per second, the drops hold on to the paint.
const HOLDS: f32 = 6.0;
/// The most the water runs back, in metres per second, and the speed over which it gets there. A drop has to stay slow
/// enough for the eye to follow, however fast the car is.
const RUNS: f32 = 0.28;
const GATHERS: f32 = 16.0;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(in crate::scenes::world) struct StandingWater {
    /// How hard it rains on the car right now, 0 to 1; it follows a bridge within a fraction of a second.
    pub rain: f32,
    /// How much water stands on the panels, 0 to 1.
    pub wet: f32,
    /// How far the wind has driven it back, in metres.
    pub flow: f32,
}

impl StandingWater {
    /// `rain` is what reaches the car, `kept` the drops that stay on it, `speed` its forward speed.
    pub fn step(&mut self, rain: f32, kept: f32, speed: f32, dt: f32) {
        self.rain += (rain - self.rain) * (1.0 - (-dt / 0.15).exp());
        // Light rain leaves dry paint between its drops, however long it lasts.
        let full = if rain > 0.01 { 0.5 + 0.5 * (rain / 0.6).min(1.0) } else { 0.0 };
        let full = full.max(kept);
        if self.wet < full {
            self.wet += (full - self.wet) * (1.0 - (-dt * rain.max(0.1) / SOAK).exp());
        } else {
            self.wet = (self.wet - dt / DRY * (1.0 + WIND_DRIES * speed.abs())).max(full);
        }
        self.flow = (self.flow + dt * runs(speed)) % SurfaceWater::CAR_FLOW_WRAP;
    }
}

/// How fast the wind of `speed` drives the water back.
fn runs(speed: f32) -> f32 {
    RUNS * (1.0 - (-(speed - HOLDS).max(0.0) / GATHERS).exp())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn after(mut water: StandingWater, rain: f32, speed: f32, seconds: f32) -> StandingWater {
        for _ in 0..(seconds * 60.0) as usize {
            water.step(rain, 0.0, speed, 1.0 / 60.0);
        }
        water
    }

    #[test]
    fn a_car_soaks_in_seconds_and_dries_sooner_in_the_wind() {
        let soaked = after(StandingWater::default(), 1.0, 0.0, 8.0);
        assert!(soaked.wet > 0.95 && soaked.rain > 0.99);
        assert!(after(StandingWater::default(), 1.0, 0.0, 1.0).wet < 0.5, "but not at once");
        let light = after(StandingWater::default(), 0.2, 0.0, 120.0).wet;
        assert!(light > 0.4 && light < 0.75, "light rain leaves gaps: {light}");
        let parked = after(soaked, 0.0, 0.0, 10.0).wet;
        let driven = after(soaked, 0.0, 50.0, 10.0).wet;
        assert!(parked > 0.7 && driven < 0.3, "{parked} {driven}");
        assert_eq!(after(soaked, 0.0, 0.0, 70.0).wet, 0.0, "a dry car costs nothing again");
    }

    #[test]
    fn water_holds_on_a_slow_car_and_levels_off_on_a_fast_one() {
        let flow = |speed| after(StandingWater::default(), 1.0, speed, 1.0).flow;
        assert_eq!(flow(0.0), 0.0);
        assert_eq!(flow(-10.0), 0.0);
        assert!(flow(14.0) > 0.08 && flow(28.0) > 1.5 * flow(14.0));
        assert!(flow(80.0) < 1.35 * flow(28.0) && flow(80.0) <= RUNS + 1e-3);
        // The fastest thread of `car_rain.wgsl`, as it slips, against the 270 mm between two of them.
        let step = RUNS * 1.3 * 1.35 * 1.76 / 60.0;
        assert!(step < 0.27 / 10.0, "a track moves {step} m a frame");
    }
}
