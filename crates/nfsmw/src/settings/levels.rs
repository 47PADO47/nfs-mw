//! The quality choices of the Enhanced look (docs/graphics-menu.md). Each is a small group of distances, counts and
//! sizes; a preset sets them all. Ultra is the standard look itself, and the lower levels are cuts from it, so tuning
//! `standard_look.toml` moves every preset. The Original PC look and the Bevy renderer keep their own budgets
//! (`appearance/budgets.rs`).
//!
//! The cuts follow measurements at 4K with DLSS: shadows, the shadows of lamps and the size of car reflections cost frame
//! time and the ray-traced textures and shadow maps cost memory, while relief, asphalt detail and the number of lamps cost
//! next to nothing and stay in every preset.

use blackbox_gfx::reflection::{ReflectionSize, content::ReflectionContent, distance::ReflectionDistance};
use blackbox_gfx::{AoQuality, ReflectionQuality};

use super::detail::DetailRange;
use super::{
    CarGeometry, CarShading, GraphicsQuality as Quality, RayTracingLevel, RendererKind, RoadReflectionResolution,
    Settings, ShadowQuality, SmokeQuality, TextureFiltering, VisualStyle, WorldDetail, look,
};

/// One quality choice.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Group {
    Shadows,
    Reflections,
    Lamps,
    Surface,
    Ambient,
    World,
    Car,
    /// Only set by the presets: the smoke has a row of its own.
    Effects,
}

/// Where a quality choice stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Level {
    Off,
    At(Quality),
    /// Some value in it was tuned by hand.
    Changed,
}

macro_rules! copy {
    ($from:expr => $to:expr; $($field:ident),* $(,)?) => { $($to.$field = $from.$field;)* };
}

/// One of four values, for Performance, Balanced, High and Ultra.
fn of<T: Copy>(quality: Quality, values: [T; 4]) -> T {
    values[quality as usize]
}

impl Group {
    pub const ALL: [Self; 8] = [
        Self::Shadows,
        Self::Reflections,
        Self::Lamps,
        Self::Surface,
        Self::Ambient,
        Self::World,
        Self::Car,
        Self::Effects,
    ];

    /// Whether the choice can be switched off altogether.
    pub fn has_off(self) -> bool {
        matches!(self, Self::Shadows | Self::Reflections | Self::Ambient)
    }

    fn select(self, s: &mut Settings, quality: Quality) {
        let ultra = look::standard();
        match self {
            Self::Shadows => shadows(s, &ultra, quality),
            Self::Reflections => reflections(s, &ultra, quality),
            Self::Lamps => lamps(s, &ultra, quality),
            Self::Surface => surface(s, &ultra, quality),
            Self::Ambient => {
                s.ao = of(quality, [AoQuality::Low, AoQuality::Medium, AoQuality::High, ultra.ao]);
            }
            Self::World => {
                use DetailRange::{Extended, Original};
                let (d, ultra) = (&mut s.detail, ultra.detail);
                d.world = of(quality, [WorldDetail::Medium, WorldDetail::High, WorldDetail::Maximum, ultra.world]);
                d.geometry_range = of(quality, [Original, Original, Extended, ultra.geometry_range]);
                d.visibility_range = of(quality, [Original, Original, Extended, ultra.visibility_range]);
                d.highest_world = of(quality, [false, false, false, ultra.highest_world]);
            }
            Self::Car => {
                let (d, ultra) = (&mut s.detail, ultra.detail);
                d.car = of(quality, [CarGeometry::Low, CarGeometry::High, CarGeometry::Highest, ultra.car]);
                d.highest_player = quality != Quality::Low && ultra.highest_player;
            }
            Self::Effects => {
                let high = SmokeQuality::High;
                s.smoke_quality = of(quality, [SmokeQuality::Standard, high, high, ultra.smoke_quality]);
            }
        }
    }

    fn switch_off(self, s: &mut Settings) {
        match self {
            Self::Shadows => {
                s.shadows = ShadowQuality::Off;
                s.appearance.lighting.sun_shadows = false;
                s.appearance.lighting.contact_shadows = false;
            }
            Self::Reflections => s.reflections = ReflectionQuality::Off,
            Self::Ambient => s.ao = AoQuality::Off,
            _ => {}
        }
    }

    fn is_off(self, s: &Settings) -> bool {
        match self {
            Self::Shadows => !s.appearance.lighting.sun_shadows,
            Self::Reflections => s.reflections == ReflectionQuality::Off,
            Self::Ambient => s.ao == AoQuality::Off,
            _ => false,
        }
    }
}

fn shadows(s: &mut Settings, ultra: &Settings, quality: Quality) {
    s.shadows = of(quality, [ShadowQuality::Low, ShadowQuality::Medium, ShadowQuality::High, ultra.shadows]);
    let (light, ultra) = (&mut s.appearance.lighting, &ultra.appearance.lighting);
    copy!(ultra => light; sun_shadows, contact_shadows, wide_shadow_detail, dense_shadow_filter, far_shadow_scale);
    copy!(ultra => light; ray_shadow_resolution, ray_soft_shadows, soft_shadows);
    let low = quality == Quality::Low;
    light.contact_shadows &= !low;
    light.wide_shadow_detail &= !low;
    light.soft_shadows &= !low;
    light.dense_shadow_filter &= !matches!(quality, Quality::Low | Quality::Balanced);
    light.far_shadows = quality == Quality::VeryHigh && ultra.far_shadows;
    light.shadow_resolution = of(quality, [1024, 2048, 2048, ultra.shadow_resolution]);
    light.shadow_detail_resolution = of(quality, [1024, 2048, 4096, ultra.shadow_detail_resolution]);
    light.shadow_distance = of(quality, [120.0, 200.0, 255.0, ultra.shadow_distance]);
    light.ray_shadow_range = of(quality, [100.0, 150.0, 210.0, ultra.ray_shadow_range]);
    light.ray_shadow_samples = of(quality, [2, 4, 4, ultra.ray_shadow_samples]);
}

fn reflections(s: &mut Settings, ultra: &Settings, quality: Quality) {
    use ReflectionDistance::Meters;
    s.reflections =
        of(quality, [ReflectionQuality::Low, ReflectionQuality::Medium, ReflectionQuality::High, ultra.reflections]);
    // The other car materials choose their own size and reach.
    if s.car_shading == CarShading::Glossy {
        let fixed = ReflectionSize::Fixed;
        s.reflection_cube_size = of(quality, [fixed(256), fixed(512), fixed(512), ultra.reflection_cube_size]);
        let extra = &mut s.reflection_extra;
        extra.distance = of(quality, [Meters(100), Meters(300), Meters(500), ultra.reflection_extra.distance]);
        extra.lod = ultra.reflection_extra.lod;
        extra.content = match quality {
            Quality::Low => ReflectionContent::Original,
            _ => ultra.reflection_extra.content,
        };
    }
    s.road_reflection_resolution = match quality {
        Quality::Low => RoadReflectionResolution::Original,
        Quality::Balanced | Quality::High => RoadReflectionResolution::Double,
        Quality::VeryHigh => ultra.road_reflection_resolution,
    };
    let (light, ultra) = (&mut s.appearance.lighting, &ultra.appearance.lighting);
    light.road_reflection_range = of(quality, [200.0, 320.0, 400.0, ultra.road_reflection_range]);
    light.ray_car_range = of(quality, [150.0, 250.0, 330.0, ultra.ray_car_range]);
    light.ray_texture_quality = of(quality, [1, 1, 2, ultra.ray_texture_quality]);
}

fn lamps(s: &mut Settings, ultra: &Settings, quality: Quality) {
    let (light, ultra) = (&mut s.appearance.lighting, &ultra.appearance.lighting);
    light.local_light_limit = of(quality, [128, 128, 160, ultra.local_light_limit]);
    light.local_light_distance = of(quality, [200.0, 250.0, 330.0, ultra.local_light_distance]);
    light.local_traffic_limit = of(quality, [2, 4, 6, ultra.local_traffic_limit]);
    light.local_shadow_count = of(quality, [0, 8, 24, ultra.local_shadow_count]);
    light.local_shadow_distance = of(quality, [80.0, 100.0, 160.0, ultra.local_shadow_distance]);
    light.local_shadow_resolution = of(quality, [1024, 1024, 1024, ultra.local_shadow_resolution]);
    light.local_light_fog_count = of(quality, [16, 16, 32, ultra.local_light_fog_count]);
    light.local_light_fog_distance = of(quality, [200.0, 250.0, 400.0, ultra.local_light_fog_distance]);
    light.local_light_fog_quality = ultra.local_light_fog_quality;
    light.moving_spill_shadows = matches!(quality, Quality::High | Quality::VeryHigh) && ultra.moving_spill_shadows;
}

fn surface(s: &mut Settings, ultra: &Settings, quality: Quality) {
    s.texture_filtering = of(quality, [TextureFiltering::Anisotropic16; 4]);
    let (light, ultra) = (&mut s.appearance.lighting, &ultra.appearance.lighting);
    light.parallax = ultra.parallax;
    light.parallax_steps = of(quality, [16, 16, 32, ultra.parallax_steps]);
    light.parallax_distance = of(quality, [40.0, 60.0, 120.0, ultra.parallax_distance]);
    light.road_detail = ultra.road_detail;
    light.road_detail_distance = of(quality, [30.0, 40.0, 80.0, ultra.road_detail_distance]);
}

/// What is traced with rays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RayMode {
    Off,
    Reflections,
    /// Reflections and the sun's shadows.
    Shadows,
    /// Those and the light that bounces off the street.
    Everything,
    /// The same, with that light followed from surface to surface.
    Paths,
}

/// How many surfaces a path may visit in [`RayMode::Paths`].
pub const PATH_BOUNCES: u32 = 3;

impl RayMode {
    pub const ALL: [Self; 5] = [Self::Off, Self::Reflections, Self::Shadows, Self::Everything, Self::Paths];
}

impl Settings {
    /// What is traced; `None` for a mix of one's own. `running`: the session has rays whatever the setting says, as when
    /// a launcher asked for them.
    pub fn ray_mode(&self, running: bool) -> Option<RayMode> {
        if self.ray_tracing == RayTracingLevel::Off && !running {
            return Some(RayMode::Off);
        }
        let light = &self.appearance.lighting;
        let reflections = (light.ray_car_reflections, light.ray_road_reflections);
        // The number of surfaces means nothing while that light is off.
        let bounces = light.bounce_light.then_some(light.diffuse_bounces);
        match (reflections, light.ray_sun_shadows, bounces) {
            ((false, false), false, None) => Some(RayMode::Off),
            ((true, true), false, None) => Some(RayMode::Reflections),
            ((true, true), true, None) => Some(RayMode::Shadows),
            ((true, true), true, Some(1)) => Some(RayMode::Everything),
            ((true, true), true, Some(PATH_BOUNCES)) => Some(RayMode::Paths),
            _ => None,
        }
    }

    pub fn select_rays(&mut self, mode: RayMode) {
        self.ray_tracing = match mode {
            RayMode::Off => RayTracingLevel::Off,
            _ => RayTracingLevel::High,
        };
        let light = &mut self.appearance.lighting;
        light.ray_car_reflections = mode != RayMode::Off;
        light.ray_road_reflections = mode != RayMode::Off;
        light.ray_sun_shadows = matches!(mode, RayMode::Shadows | RayMode::Everything | RayMode::Paths);
        light.bounce_light = matches!(mode, RayMode::Everything | RayMode::Paths);
        light.diffuse_bounces = if mode == RayMode::Paths { PATH_BOUNCES } else { 1 };
    }

    /// Whether the quality choices of this file apply: the native renderer with the Enhanced look or a mix of one's own.
    pub fn has_levels(&self) -> bool {
        self.renderer == RendererKind::Blackbox && self.appearance.style != VisualStyle::OriginalPc
    }

    /// Set one quality choice. `None` is off, where the choice has that.
    pub fn select_level(&mut self, group: Group, quality: Option<Quality>) {
        match quality {
            Some(quality) => group.select(self, quality),
            None => group.switch_off(self),
        }
    }

    /// Where a quality choice stands.
    pub fn level(&self, group: Group) -> Level {
        if group.is_off(self) {
            return Level::Off;
        }
        let same = |quality: &Quality| {
            let mut asked = *self;
            group.select(&mut asked, *quality);
            asked == *self
        };
        // Several presets can share a level; the one that was chosen is the one to name.
        let chosen = self.appearance.quality;
        let found = [chosen].into_iter().chain(Quality::ALL.into_iter().rev()).find(same);
        found.map_or(Level::Changed, Level::At)
    }

    /// Set every quality choice to a preset's.
    pub(super) fn select_levels(&mut self, quality: Quality) {
        self.appearance.quality = quality;
        self.graphics_preset = super::GraphicsPreset::Custom;
        for group in Group::ALL {
            group.select(self, quality);
        }
    }

    /// The one slider for how dark the night is: the night sky and the moon's light together, 1 as in the standard
    /// look. `None` when they were tuned apart.
    pub fn night_brightness(&self) -> Option<f32> {
        let (light, usual) = (&self.appearance.lighting, &look::standard().appearance.lighting);
        let sky = light.night_sky_brightness / usual.night_sky_brightness;
        let moon = light.moonlight / usual.moonlight;
        ((sky - moon).abs() < 0.02).then_some((sky * 100.0).round() / 100.0)
    }

    pub fn set_night_brightness(&mut self, brightness: f32) {
        let usual = look::standard().appearance.lighting;
        let light = &mut self.appearance.lighting;
        light.night_sky_brightness = usual.night_sky_brightness * brightness;
        light.moonlight = usual.moonlight * brightness;
    }
}

#[cfg(test)]
#[path = "levels_tests.rs"]
mod tests;
