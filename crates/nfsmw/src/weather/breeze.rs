//! The wind over the city: one slowly turning direction with gusts, stronger the harder it rains, and in windy weather.
use glam::Vec3;

/// Metres a second in the lightest rain, and what the hardest adds.
const STRENGTH: [f32; 2] = [0.8, 6.0];
/// Metres a second in windy weather.
const WINDY: f32 = 9.0;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Breeze {
    seconds: f64,
    amount: f32,
    windy: f32,
}

impl Breeze {
    pub fn step(&mut self, dt: f32, amount: f32) {
        self.seconds += f64::from(dt);
        self.amount = amount.clamp(0.0, 1.0);
    }

    /// How windy the weather is of its own, 0 to 1.
    pub fn set_windy(&mut self, windy: f32) {
        self.windy = windy.clamp(0.0, 1.0);
    }

    /// Where the gusts are, from -1 to 1.
    pub fn gust(&self) -> f32 {
        let wave = |rate: f64, start: f64| (self.seconds * rate + start).sin() as f32;
        0.6 * wave(0.31, 0.4) + 0.4 * wave(0.83, 2.1)
    }

    /// Metres a second, level.
    pub fn velocity(&self) -> Vec3 {
        let wave = |rate: f64, start: f64| (self.seconds * rate + start).sin() as f32;
        let heading = 0.9 + 0.5 * wave(0.021, 0.0) + 0.25 * wave(0.057, 1.3);
        let strength = (STRENGTH[0] + STRENGTH[1] * self.amount.powf(1.5)).max(WINDY * self.windy);
        let uneven = 0.15 + 0.25 * self.amount.max(self.windy);
        Vec3::new(heading.cos(), heading.sin(), 0.0) * strength * (1.0 + uneven * self.gust())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_storm_blows_harder_than_drizzle_and_neither_ever_jumps() {
        let strongest = |amount: f32| {
            let mut breeze = Breeze::default();
            let (mut last, mut most) = (None::<Vec3>, 0.0f32);
            for _ in 0..60 * 120 {
                breeze.step(1.0 / 60.0, amount);
                let now = breeze.velocity();
                assert!(last.is_none_or(|last| last.distance(now) < 0.1), "{last:?} {now:?}");
                most = most.max(now.length());
                last = Some(now);
            }
            most
        };
        let (light, storm) = (strongest(0.3), strongest(1.0));
        assert!(light < 2.6 && storm > 6.5 && storm < 10.0, "{light} {storm}");
    }
}
