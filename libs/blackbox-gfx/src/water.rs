//! Shared surface-water inputs and world-anchored coverage for shading and contact effects.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct SurfaceWater {
    pub dampness: f32,
    pub pooling: f32,
    /// Simulation seconds; independent of camera movement and time-of-day scrubbing.
    pub time: f32,
    pub rain: f32,
    /// The rain is just over: puddles draw back softly, and the sun raises a haze from the road.
    pub drying: f32,
    /// Rain that lands on the cars near the camera: none under cover.
    pub car_rain: f32,
    /// Water that stands on the cars: it comes with rain within seconds, and the wind of driving dries it off.
    pub car_wet: f32,
    /// How far the wind has driven that water back over the panels, in metres; it wraps at [`Self::CAR_FLOW_WRAP`].
    pub car_flow: f32,
}

impl SurfaceWater {
    pub const CAR_FLOW_WRAP: f32 = 1024.0;

    pub fn sanitized(self) -> Self {
        let unit = |v: f32| match v.is_finite() {
            true => v.clamp(0.0, 1.0),
            false => 0.0,
        };
        Self {
            dampness: unit(self.dampness),
            pooling: unit(self.pooling),
            rain: unit(self.rain),
            drying: unit(self.drying),
            car_rain: unit(self.car_rain),
            car_wet: unit(self.car_wet),
            car_flow: match self.car_flow.is_finite() {
                true => self.car_flow.rem_euclid(Self::CAR_FLOW_WRAP),
                false => 0.0,
            },
            time: match self.time.is_finite() {
                true => self.time.max(0.0),
                false => 0.0,
            },
        }
    }

    /// Flat receiver threshold supplied to both the road shader and contact queries.
    pub fn puddle_threshold(self, coverage: f32) -> Option<f32> {
        (self.pooling > 0.0 && coverage > 0.0).then(|| 0.66 - 0.48 * self.pooling * coverage.min(1.0))
    }

    /// Approximate coverage, not terrain drainage. Coordinates are metres in the surface's horizontal plane.
    /// The caller must restrict this to suitable materials and apply slope/exposure separately.
    pub fn puddle(self, xy: [f32; 2], coverage: f32, scale: f32) -> f32 {
        let Some(threshold) = self.puddle_threshold(coverage) else { return 0.0 };
        if !xy.into_iter().all(f32::is_finite) {
            return 0.0;
        }
        let p = xy.map(|v| v / scale.max(0.25));
        let field = noise(p) * 0.7 + noise(p.map(|v| v * 3.7 + 19.0)) * 0.3;
        smooth(threshold - 0.025, threshold + 0.025, field) * self.pooling
    }
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(1597334677) ^ (y as u32).wrapping_mul(3812015801);
    h = (h ^ (h >> 16)).wrapping_mul(2246822519);
    ((h ^ (h >> 13)) & 65535) as f32 / 65535.0
}
fn noise(p: [f32; 2]) -> f32 {
    let [x, y] = p.map(|v| v.floor() as i32);
    let [u, v] = p.map(|v| {
        let f = v - v.floor();
        f * f * (3.0 - 2.0 * f)
    });
    let mix = |a, b, t| a + (b - a) * t;
    mix(mix(hash(x, y), hash(x + 1, y), u), mix(hash(x, y + 1), hash(x + 1, y + 1), u), v)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn road_reflection_controls_reject_nonfinite_and_bound_trace_cost() {
        let options = crate::RenderExperiments {
            road_reflection_range: f32::INFINITY,
            road_reflection_fade: f32::NAN,
            ray_road_blend: f32::INFINITY,
            ray_car_range: f32::NAN,
            ray_car_blend: f32::NEG_INFINITY,
            ray_road_screen_reuse: f32::NAN,
            ..Default::default()
        }
        .sanitized();
        assert_eq!(options.road_reflection_range, 320.0);
        assert_eq!(options.road_reflection_fade, 0.65);
        assert_eq!(options.ray_road_blend, 1.0);
        assert_eq!(options.ray_car_range, 320.0);
        assert_eq!(options.ray_car_blend, 1.0);
        assert_eq!(options.ray_road_screen_reuse, 1.0);
        let options = crate::RenderExperiments { road_reflection_range: 10000.0, road_reflection_fade: 0.0, ..options }
            .sanitized();
        assert_eq!(options.road_reflection_range, 800.0);
        assert_eq!(options.road_reflection_fade, 0.1);
    }

    #[test]
    fn puddles_are_stable_continuous_and_grow_with_accumulation() {
        let wet = SurfaceWater { dampness: 1.0, pooling: 1.0, ..Default::default() };
        let damp = SurfaceWater { pooling: 0.3, ..wet };
        // Intermediate coverage exercises both exposed asphalt and full pools along this transect.
        let coverage = 0.45;
        let mut occupied = 0;
        for x in -100..100 {
            let p = [x as f32 * 0.7, 17.3];
            let full = wet.puddle(p, coverage, 7.0);
            assert!((0.0..=1.0).contains(&full));
            assert!(full >= damp.puddle(p, coverage, 7.0));
            assert!((full - wet.puddle([p[0] + 0.001, p[1]], coverage, 7.0)).abs() < 0.01);
            occupied += usize::from(full > 0.1);
            assert_eq!(full, SurfaceWater { time: 1000.0, ..wet }.puddle(p, coverage, 7.0));
        }
        assert!(occupied > 10 && occupied < 180, "patches must have both wet and exposed regions");
        assert_eq!(SurfaceWater::default().puddle([0.0; 2], 1.0, 7.0), 0.0);
    }
}
