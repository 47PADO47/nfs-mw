//! How one driver drives: small, lasting differences, so that a queue does not move as one block.

use blackbox_roads::{RandomSource, SplitMix};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Style {
    /// How hard the driver likes to pull away and to brake, m/s squared.
    pub accel: f32,
    pub decel: f32,
    /// The hardest braking accepted for a light that turns amber; with less room the driver carries on.
    pub amber: f32,
    /// Seconds kept behind a moving car, and metres kept behind a standing one.
    pub headway: f32,
    pub gap: f32,
    /// Metres left between the front of the car and the stop line.
    pub short: f32,
    /// Seconds from seeing the way free to moving off.
    pub reaction: f32,
    /// Seconds before a turn the indicator goes on.
    pub signal_lead: f32,
    /// Seconds from one flash of the indicator to the next.
    pub blink: f32,
}

impl Style {
    /// The style of the car with this entity id. A `heavy` one (a tractor) is slower in everything.
    pub fn new(entity: u32, heavy: bool) -> Self {
        let mut rng = SplitMix(u64::from(entity).wrapping_mul(0xA24B_AED4_963E_E407));
        let mut between = |low: f32, high: f32| low + (high - low) * rng.next_f32();
        let weight = if heavy { 0.7 } else { 1.0 };
        Self {
            accel: between(1.5, 2.4) * weight,
            decel: between(1.8, 2.8) * weight,
            amber: between(3.0, 4.0) * weight,
            headway: between(1.0, 1.6),
            gap: between(1.6, 3.0),
            short: between(0.3, 1.4),
            reaction: between(0.35, 1.2),
            signal_lead: between(3.0, 4.6),
            blink: between(0.62, 0.76),
        }
    }
}
