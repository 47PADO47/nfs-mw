//! Burning gas that streams out of a pipe, flares and tears apart on a curved path, as opposed to a steady jet.
use glam::{Mat4, Vec3};

/// The path is a quadratic curve in world metres from the nozzle, so gas leaving a side pipe can be swept back along
/// the car. The volume's `to_world` must be [`Fireball::bounds`]; its contact plane, if any, is relative to the nozzle.
#[derive(Debug, Clone, Copy)]
pub struct Fireball {
    pub nozzle: Vec3,
    /// Middle control point of the curve, from the nozzle. It lies along the pipe.
    pub control: Vec3,
    /// End of the curve, from the nozzle.
    pub tip: Vec3,
    /// How far the end climbs above the curve. The gas leaves along the pipe and rises as it slows.
    pub rise: f32,
    /// Colour of the last wisps; the volume's root and tail colours are the stream and the fire.
    pub tips: [f32; 3],
    pub nozzle_radius: f32,
    /// Radius of the gas where it is widest.
    pub radius: f32,
    /// How far along the path the gas has come since ignition; 1 and up is all the way.
    pub front: f32,
    /// How far the last gas has left the nozzle behind; 0 or less while the pipe still burns.
    pub back: f32,
    /// How white-hot the inside burns: 0 keeps the flame's own colours, 1 is the usual heat.
    pub core: f32,
    /// Strength of the light it throws on its surroundings, at this moment.
    pub glow: f32,
    /// How unevenly it burns: 0 is a steady torch, 1 is usual, up to 2.
    pub erratic: f32,
}

impl Fireball {
    /// Turbulence throws wisps this far beyond the nominal radius.
    const REACH: f32 = 2.3;

    /// Fuel in the gas that left the pipe at `born` seconds: mostly bursts, now and then next to nothing. The shader
    /// evaluates the same function, so light, sparks and smoke can follow the flame.
    pub fn supply(born: f32, seed: f32) -> f32 {
        let salt = (seed * 4096.0) as u32;
        let mixed = 0.50 * wander(born * 41.0, salt)
            + 0.28 * wander(born * 97.0, salt.wrapping_add(1))
            + 0.22 * wander(born * 13.0, salt.wrapping_add(2));
        let t = ((mixed - 0.32) / 0.36).clamp(0.0, 1.0);
        0.05 + 1.45 * t * t * (3.0 - 2.0 * t)
    }

    /// The point at `at` (0 to 1) along the path, from the nozzle.
    pub fn along(&self, at: f32) -> Vec3 {
        self.control * (2.0 * at * (1.0 - at)) + self.tip * (at * at) + Vec3::Z * (self.rise * at * at * at)
    }

    /// Approximate length of the path in metres.
    pub fn length(&self) -> f32 {
        (0.5 * self.tip.length() + 0.5 * (self.control.length() + self.tip.distance(self.control))).max(1e-3)
    }

    /// The world-axis box that holds the gas, as a transform of the unit cube.
    pub fn bounds(&self) -> Mat4 {
        let mut low = Vec3::ZERO;
        let mut high = Vec3::ZERO;
        for step in 1..=8 {
            let point = self.along(step as f32 / 8.0);
            low = low.min(point);
            high = high.max(point);
        }
        let reach = Vec3::splat(self.radius * Self::REACH);
        let (low, high) = (low - reach, high + reach);
        Mat4::from_translation(self.nozzle + (low + high) * 0.5) * Mat4::from_scale(high - low)
    }
}

fn dice(cell: i32, salt: u32) -> f32 {
    let mut hash = (cell as u32).wrapping_mul(0x9e37_79b9) ^ salt.wrapping_mul(0x85eb_ca6b);
    hash = (hash ^ (hash >> 15)).wrapping_mul(0x2c1b_3c6d);
    hash = (hash ^ (hash >> 12)).wrapping_mul(0x297a_2d39);
    ((hash ^ (hash >> 15)) >> 8) as f32 / 16_777_216.0
}

/// A value that wanders between 0 and 1, about once per unit of `at`.
fn wander(at: f32, salt: u32) -> f32 {
    let cell = at.floor();
    let t = at - cell;
    let (from, to) = (dice(cell as i32, salt), dice(cell as i32 + 1, salt));
    from + (to - from) * t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fuel_comes_in_irregular_bursts_with_gaps() {
        let fuel: Vec<_> = (0..2000).map(|i| Fireball::supply(i as f32 / 200.0, 3.7)).collect();
        assert!(fuel.iter().all(|f| (0.049..=1.501).contains(f)));
        let rich = fuel.iter().filter(|f| **f > 1.0).count();
        let lean = fuel.iter().filter(|f| **f < 0.35).count();
        assert!((400..1400).contains(&rich) && (100..900).contains(&lean), "{rich} rich, {lean} lean");
        let other: Vec<_> = (0..2000).map(|i| Fireball::supply(i as f32 / 200.0, 3.7 + 7.17)).collect();
        let alike = fuel.iter().zip(&other).filter(|(a, b)| (**a - **b).abs() < 0.1).count();
        assert!(alike < 700, "two pipes burn alike in {alike} of 2000 moments");
    }

    #[test]
    fn bounds_hold_a_side_plume_that_is_swept_back() {
        let ball = Fireball {
            nozzle: Vec3::new(100.0, 50.0, 1.0),
            control: Vec3::Y * 0.4,
            tip: Vec3::new(-0.8, 0.4, 0.1),
            rise: 0.4,
            tips: [1.0; 3],
            nozzle_radius: 0.04,
            radius: 0.2,
            front: 1.0,
            back: 0.0,
            core: 1.0,
            glow: 1.0,
            erratic: 1.0,
        };
        let inverse = ball.bounds().inverse();
        for step in 0..=10 {
            for side in [Vec3::X, Vec3::Y, Vec3::Z, Vec3::NEG_X, Vec3::NEG_Y, Vec3::NEG_Z] {
                let point = ball.nozzle + ball.along(step as f32 / 10.0) + side * ball.radius;
                assert!(inverse.transform_point3(point).abs().max_element() < 0.5);
            }
        }
        assert!(ball.length() > ball.tip.length() && ball.length() < 1.3);
    }
}
