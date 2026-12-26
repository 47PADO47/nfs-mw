use crate::settings::{RoadReflectionResolution, RoadReflections};

/// The film on a road just after the rain, and how full its low spots are.
const FRESH_FILM: f32 = 0.55;
const FRESH_POOLS: f32 = 0.7;

pub(crate) struct WetRoad {
    pub quality: RoadReflections,
    pub resolution: RoadReflectionResolution,
    pub instances: Vec<blackbox_gfx::Instance>,
    pub wetness: f32,
    pub drainage: bool,
    /// Wets and dries at the pace of a real road, and light rain leaves it less than soaked.
    pub gradual: bool,
    /// How much of a rain that has just stopped is still about, 0 to 1: puddles stay on a drying road.
    pub fresh: f32,
    /// The camera is under cover: no drops fall into the water around it.
    pub sheltered: bool,
    /// The roads of the world that lie under a roof (`roofs.rs`).
    pub(super) roofs: Vec<blackbox_gfx::ShelteredRoad>,
    pooling: f32,
    time: f32,
    rain: f32,
    pub override_amount: Option<f32>,
    /// How a mod's wet road variant wets and dries the road (`WETROAD/<value>/profile.toml`); the game's own when `None`.
    profile: Option<std::sync::Arc<blackbox_modding::content::WetRoadProfile>>,
}
impl Default for WetRoad {
    fn default() -> Self {
        Self {
            quality: Default::default(),
            resolution: Default::default(),
            instances: Vec::new(),
            wetness: 0.0,
            drainage: false,
            gradual: false,
            fresh: 0.0,
            sheltered: false,
            roofs: Vec::new(),
            pooling: 0.0,
            time: 0.0,
            rain: 0.0,
            profile: None,
            override_amount: std::env::var("NFSMW_ROAD_WETNESS")
                .ok()
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite())
                .map(|v| v.clamp(0.0, 1.0)),
        }
    }
}
impl WetRoad {
    /// The wet road variant the player chose, if it is a mod's (`None`: the game's own wet road).
    pub fn set_profile(&mut self, profile: Option<std::sync::Arc<blackbox_modding::content::WetRoadProfile>>) {
        self.profile = profile;
    }
    fn look(&self) -> blackbox_modding::content::WetRoadProfile {
        self.profile.as_deref().copied().unwrap_or_default()
    }
    #[cfg(test)]
    pub fn step(&mut self, dt: f32, raining: bool) {
        self.step_rain(dt, u8::from(raining) as f32);
    }
    pub fn step_rain(&mut self, dt: f32, intensity: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.dry_or_soak(dt, intensity);
        self.keep_puddles();
    }
    /// A road that just had rain is no drier than this, however long ago it was: a thin film, and water in the low spots.
    fn keep_puddles(&mut self) {
        self.wetness = self.wetness.max(FRESH_FILM * self.fresh);
        self.pooling = self.pooling.max(FRESH_POOLS * self.fresh);
    }
    fn dry_or_soak(&mut self, dt: f32, intensity: f32) {
        let intensity = match intensity.is_finite() {
            true => intensity.clamp(0.0, 1.0),
            false => 0.0,
        };
        let raining = intensity > 0.0;
        let target = match self.gradual && raining {
            true => 0.55 + 0.45 * intensity.min(0.6) / 0.6,
            false => u8::from(raining) as f32,
        };
        self.rain = intensity;
        self.time = (self.time + dt) % 4096.0;
        // Pools form after saturation. In drainage mode the low spots retain water as the film thins.
        let pool_target = ((self.wetness - 0.45) / 0.55).clamp(0.0, 1.0) * intensity;
        let look = self.look();
        let (rate, pace) = match raining {
            true => (0.08, look.soak),
            false if self.drainage => (0.028, look.dry),
            false => (0.45, look.dry),
        };
        let pace = pace * if self.gradual { 0.2 } else { 1.0 };
        let rate = rate * pace;
        self.pooling += (pool_target - self.pooling) * (1.0 - (-rate * dt).exp());
        if self.drainage && !raining {
            self.wetness *= (-0.065 * dt * pace).exp();
            if self.wetness.max(self.pooling) < 0.005 {
                self.wetness = 0.0;
                self.pooling = 0.0;
            }
            return;
        }
        // Elapsed-time adaptation of the original per-render-call 0.005 recurrence at 60 Hz.
        self.wetness = target + (self.wetness - target) * 0.995_f32.powf(60.0 * dt * pace);
        if !raining && self.wetness < 0.05 {
            self.wetness = 0.0;
        }
    }
    /// As wet as rain of this intensity makes the road in the end, or dry without it.
    pub fn settle(&mut self, intensity: f32) {
        self.wetness = f32::from(u8::from(intensity > 0.0));
        self.pooling = self.wetness * intensity.clamp(0.0, 1.0);
        self.rain = intensity;
        self.keep_puddles();
    }
    pub fn amount(&self) -> f32 {
        let residual = if self.drainage { self.pooling * 0.35 } else { 0.0 };
        self.override_amount.unwrap_or((self.wetness.max(residual) * self.look().film).clamp(0.0, 1.0))
    }
    pub fn water(&self) -> blackbox_gfx::SurfaceWater {
        blackbox_gfx::SurfaceWater {
            dampness: self.amount(),
            pooling: self.override_amount.unwrap_or((self.pooling * self.look().pooling).clamp(0.0, 1.0)),
            time: self.time,
            rain: if self.sheltered { 0.0 } else { self.rain },
            drying: self.fresh,
            ..Default::default()
        }
    }
    /// The wetness a developer holds, which cars take over.
    pub fn held(&self) -> f32 {
        self.override_amount.unwrap_or(0.0)
    }
    pub fn eligible(&self) -> bool {
        self.quality != RoadReflections::Off && self.amount() > 0.001
    }
    pub fn contribution(&self) -> f32 {
        if self.quality == RoadReflections::Off {
            return 0.0;
        }
        self.amount()
    }
}
