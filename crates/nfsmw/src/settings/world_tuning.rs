//! Runtime world settings.
use super::*;

/// The settings a running world reads each frame: the physics clock and the animation clock rates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorldTuning {
    pub game_speed: f32,
    /// Real-time simulation cadence; rendering has its own independent limit.
    pub physics_rate_hz: u32,
    pub animation_speed: f32,
    /// The player car's model scale, 0.25 to 4 (Extra Options `CarScale`).
    pub car_scale: f32,
    pub show_hud_on_look_back: bool,
    /// The rear-view mirror is on: the GPS arrow lies farther away then.
    pub rear_view_mirror: bool,
    /// Lift the engine's rev limiter (Extra Options `NoRevLimiter`).
    pub no_rev_limiter: bool,
    /// Traffic cars signal their turns and lane changes.
    pub turn_signals: bool,
    /// Draw the cop health bars (`Settings::cop_health_bars`).
    pub cop_health_bars: bool,
    pub enhanced_exhaust: bool,
    /// Glowing activity marker rings; only on the blackbox renderer, which draws them.
    pub enhanced_event_rings: bool,
    /// Show the next race gate on the map.
    pub race_checkpoints: bool,
    pub gps_guidance: GpsGuidance,
    /// Use the authored camera focus range during in-engine scenes.
    pub scene_depth_of_field: bool,
    pub exhaust_style: ExhaustStyle,
    pub weather: EnhancedWeather,
    pub backfire_style: BackfireStyle,
    pub spark_tuning: SparkTuning,
    pub tail_trail_style: TailTrailStyle,
    /// The Speedbreaker tunables (`NFSMWSpeedFixerSettings.ini`).
    pub speedbreaker: SpeedbreakerTuning,
    /// The high-speed radial blur: on or off, and its strength.
    pub motion_blur: MotionBlur,
    /// The colour grading strength, 0 to 1 (`grading_strength`).
    pub grading_strength: f32,
    pub rain_droplet_scale: f32,
    /// The restored sparks and the speed trail (`[xenon_effects]`).
    pub xenon_effects: XenonEffects,
    /// The camera's contact shake, a multiplier from 0 (none) to 1 (as it is) (`[custom_hud] camera_shake`).
    pub camera_shake: f32,
    /// How far the Dynamic FOV camera widens with speed, a multiplier of the widening (`[custom_hud] fov_intensity`).
    pub fov_intensity: f32,
    /// How the tire smoke is coloured (`smoke_color_mode`, `smoke_color`).
    pub smoke_tint: SmokeTint,
    /// Which game moments play (`[game_moments]`).
    pub game_moments: game_moments::GameMoments,
}

impl Default for WorldTuning {
    fn default() -> Self {
        Self {
            game_speed: DEFAULT_GAME_SPEED,
            physics_rate_hz: DEFAULT_PHYSICS_RATE_HZ,
            animation_speed: DEFAULT_ANIMATION_SPEED,
            show_hud_on_look_back: DEFAULT_SHOW_HUD_ON_LOOK_BACK,
            rear_view_mirror: true,
            car_scale: DEFAULT_CAR_SCALE,
            no_rev_limiter: DEFAULT_NO_REV_LIMITER,
            turn_signals: false,
            cop_health_bars: DEFAULT_COP_HEALTH_BARS,
            enhanced_exhaust: false,
            enhanced_event_rings: false,
            race_checkpoints: false,
            gps_guidance: GpsGuidance::default(),
            scene_depth_of_field: super::DEFAULT_SCENE_DEPTH_OF_FIELD,
            exhaust_style: ExhaustStyle::default(),
            weather: EnhancedWeather::default(),
            backfire_style: BackfireStyle::default(),
            spark_tuning: SparkTuning::default(),
            tail_trail_style: TailTrailStyle::default(),
            speedbreaker: SpeedbreakerTuning::default(),
            motion_blur: MotionBlur::default(),
            grading_strength: super::grading::DEFAULT_STRENGTH,
            rain_droplet_scale: 0.5,
            xenon_effects: XenonEffects::default(),
            camera_shake: hud::DEFAULT_CAMERA_SHAKE,
            fov_intensity: hud::DEFAULT_FOV_INTENSITY,
            smoke_tint: SmokeTint::default(),
            game_moments: game_moments::GameMoments::default(),
        }
    }
}

impl From<&Settings> for WorldTuning {
    fn from(s: &Settings) -> Self {
        // A stock run keeps the original's values whatever a menu changed since the start (`parity/stock.rs`).
        let s = &crate::parity::stock::effective(s);
        Self {
            game_speed: s.game_speed,
            physics_rate_hz: s.physics_rate_hz,
            animation_speed: s.animation_speed,
            show_hud_on_look_back: s.show_hud_on_look_back,
            rear_view_mirror: s.rear_view_mirror,
            car_scale: s.car_scale,
            no_rev_limiter: s.no_rev_limiter,
            turn_signals: s.turn_signals,
            cop_health_bars: s.cop_health_bars,
            enhanced_exhaust: s.enhanced_exhaust,
            enhanced_event_rings: s.enhanced_event_rings && s.renderer == RendererKind::Blackbox,
            race_checkpoints: s.race_checkpoints,
            gps_guidance: s.gps_guidance,
            scene_depth_of_field: s.scene_depth_of_field && s.renderer == RendererKind::Blackbox,
            exhaust_style: s.exhaust_style,
            weather: s.enhanced_weather,
            backfire_style: s.backfire_style,
            spark_tuning: s.spark_tuning,
            tail_trail_style: s.tail_trail_style,
            speedbreaker: s.speedbreaker,
            motion_blur: MotionBlur::from(s),
            grading_strength: s.grading_strength,
            rain_droplet_scale: s.rain_droplet_scale,
            xenon_effects: s.xenon_effects,
            camera_shake: s.hud_options.camera_shake,
            fov_intensity: s.hud_options.fov_intensity,
            smoke_tint: SmokeTint { mode: s.smoke_color_mode, color: s.smoke_color },
            game_moments: s.game_moments,
        }
    }
}
