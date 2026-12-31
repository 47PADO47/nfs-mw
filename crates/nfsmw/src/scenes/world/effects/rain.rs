//! Runtime-installed PC precipitation textures; no generated replacement sprites.
use super::super::WorldScene;
use super::body_rain::WaterLight;
use crate::settings::RainStyle;
use crate::weather::lens_water::LensDrop;
use blackbox_gfx::{BlendMode, DistortionRegion, EffectLayer, Rainfall, ScreenDistortion, TexturedEffect, WaterDrop};
use blackbox_hash::bstring_hash;
use glam::Vec3;
use std::cell::RefCell;

thread_local! {
    /// The falling drops' quads of the frame being built; the vertices go to the renderer, the quads do not.
    static QUADS: RefCell<Vec<([Vec3; 4], usize)>> = const { RefCell::new(Vec::new()) };
}

/// What the falling rain is drawn for.
pub(super) struct RainView<'a> {
    pub camera: Vec3,
    pub night: f32,
    /// The light on the enhanced rain, or the original's drops without it.
    pub enhanced: Option<&'a WaterLight<'a>>,
}

pub(super) struct RainEffects {
    falling: Option<TexturedEffect>,
    /// Drawn by the renderer, drop by drop.
    rainfall: Option<Rainfall>,
    lens: Option<ScreenDistortion>,
}
impl RainEffects {
    pub(super) fn append(self, layer: &mut EffectLayer) {
        if let Some(batch) = self.falling {
            layer.textured.push(batch);
        }
        layer.rainfall = self.rainfall;
        layer.distortion = self.lens;
    }
}
impl WorldScene {
    pub(super) fn rain_effects(&self, view: &RainView<'_>) -> RainEffects {
        let (camera, night) = (view.camera, view.night);
        let style = view.enhanced.map_or(RainStyle::Original, |_| self.tuning.weather.rain_style);
        let rainfall = view.enhanced.filter(|_| style == RainStyle::Enhanced).map(|light| {
            let ground = self.players.lead().map_or(camera.z - 1.5, |drive| drive.position().z);
            self.rain.rainfall([light.air(), light.haze], light.night, ground)
        });
        let textures = &self.residency.shared.materials;
        // Use the nearest powered bulbs, even when their surface shadow slots are occupied.
        let lamps = &self.street_glows[..self.street_glows.len().min(12)];
        let flash = self.storm.ambient();
        let falling = textures
            .get(&bstring_hash("RAINDROP"))
            .filter(|_| style == RainStyle::Original)
            .map(|&(texture, _)| {
                let mut vertices = Vec::with_capacity(self.rain.falling() * 6);
                QUADS.with_borrow_mut(|quads| {
                    quads.clear();
                    self.rain.quads(camera, quads);
                    for &(quad, cell) in quads.iter() {
                        let u = cell as f32 * 0.1;
                        EffectLayer::particle_quad_uv(
                            &mut vertices,
                            quad,
                            drop_light((quad[0] + quad[2]) * 0.5, lamps, night, flash),
                            [0.0; 2],
                            [[u, 0.0], [u + 0.1, 1.0]],
                        );
                    }
                });
                TexturedEffect { texture, blend: BlendMode::AlphaBlend, vertices }
            })
            .filter(|effect| !effect.vertices.is_empty());
        let lens = textures
            .get(&bstring_hash("RAINDROPPC"))
            .map(|&(texture, _)| {
                let scale = self.tuning.rain_droplet_scale;
                // Without the enhanced surfaces the original's drops stay as they were.
                let shown = scale > 0.0 && (view.enhanced.is_none() || self.tuning.weather.lens_drops);
                let regions = match view.enhanced.filter(|_| style != RainStyle::Original) {
                    _ if !shown => Vec::new(),
                    Some(_) => {
                        let water = self.rain.lens_water();
                        water.drops().iter().map(|drop| water_region(drop, water.aspect(), scale)).collect()
                    }
                    None => {
                        let lens = self.rain.lens().iter().filter(|d| d.remaining > 0.0 && d.size > 0.0);
                        lens.map(|d| lens_region(d, scale)).collect()
                    }
                };
                ScreenDistortion { texture, regions }
            })
            .filter(|effect| !effect.regions.is_empty());
        RainEffects { falling, rainfall, lens }
    }
}

fn drop_light(at: Vec3, lamps: &[super::super::local_lights::StreetGlow], night: f32, flash: Vec3) -> [u8; 4] {
    if flash == Vec3::ZERO && (night <= 0.0 || lamps.is_empty()) {
        return [128; 4];
    }
    let lit = (lamp_light(at, lamps) * night + flash).min(Vec3::ONE);
    (Vec3::splat(128.0) + lit * 126.0).extend(128.0 + lit.max_element() * 56.0).to_array().map(|x| x as u8)
}

/// What the street lamps above `at` give to water in the air.
pub(super) fn lamp_light(at: Vec3, lamps: &[super::super::local_lights::StreetGlow]) -> Vec3 {
    let mut light = Vec3::ZERO;
    for lamp in lamps {
        let delta = lamp.at - at;
        let d2 = delta.length_squared();
        if delta.z <= 0.0 || d2 >= 400.0 || lamp.intensity <= 0.0 {
            continue;
        }
        let cone = ((delta.z / d2.sqrt() - 0.22) / 0.47).clamp(0.0, 1.0);
        let edge = 1.0 - d2 / 400.0;
        let tint = match lamp.style.warning() {
            true => lamp.style.tint() * 0.30,
            false => lamp.state.colour,
        };
        light += tint * (lamp.intensity * cone * cone * edge * edge);
    }
    light
}

fn lens_region(d: &crate::weather::lens::Droplet, scale: f32) -> DistortionRegion {
    let size = d.size * 0.12;
    let [x, y] = d.position.to_array();
    DistortionRegion {
        rect: [
            x + size * 0.25 * (1.0 - scale),
            y - size * 0.25 * (1.0 + scale),
            size * 0.5 * scale,
            size * 0.5 * scale,
        ],
        uv_rect: [0.0, 1.0, 1.0, -1.0],
        sample_transform: [
            x + size * (0.25 - 0.5 * scale),
            y + size * (0.5 * scale - 0.25),
            size * scale,
            -size * scale,
        ],
        opacity: 3.0 * d.remaining / d.lifetime,
        brightness: 1.2,
        water: None,
    }
}

/// The size of [`crate::weather::lens_water`] is that of the default setting.
fn water_region(drop: &LensDrop, aspect: f32, scale: f32) -> DistortionRegion {
    // Runs draw a drop out, and it needs room for its longer side.
    let stretch = 1.0 + (drop.velocity.length() * 2.0).min(0.5);
    let half = drop.radius() * (scale / 0.5) * stretch.sqrt();
    let (x, y) = (drop.at.x / aspect, drop.at.y);
    let (wide, high) = (half / aspect, half);
    DistortionRegion {
        rect: [x - wide, y - high, wide * 2.0, high * 2.0],
        uv_rect: [-1.0, -1.0, 2.0, 2.0],
        sample_transform: [x, y, wide, high],
        opacity: drop.opacity(),
        brightness: 1.0,
        water: Some(WaterDrop { shape: drop.shape, stretch, angle: (-drop.velocity.x).atan2(drop.velocity.y) }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rain_brightens_only_below_powered_night_lamps() {
        let lamps = [super::super::super::local_lights::StreetGlow {
            style: Default::default(),
            at: Vec3::Z * 6.0,
            intensity: 1.0,
            x: Vec3::ZERO,
            y: Vec3::ZERO,
            glass: false,
            lens: None,
            state: super::super::super::local_lights::LampState { colour: Vec3::new(1.28, 0.92, 0.62), level: 1.0 },
        }];
        let lit = drop_light(Vec3::ZERO, &lamps, 1.0, Vec3::ZERO);
        assert!(lit[0] > lit[2] && lit[3] > 128);
        assert_eq!(drop_light(Vec3::ZERO, &lamps, 0.0, Vec3::ZERO), [128; 4]);
        assert_eq!(drop_light(Vec3::Z * 7.0, &lamps, 1.0, Vec3::ZERO), [128; 4]);
        assert_eq!(drop_light(Vec3::X * 30.0, &lamps, 1.0, Vec3::ZERO), [128; 4]);
    }

    #[test]
    fn lens_size_preserves_position_and_refraction_ratio() {
        let mut rain = crate::weather::lens::LensRain::default();
        rain.update(0.016, 0.0, true);
        let d = &rain.visible(true)[0];
        let original = lens_region(d, 1.0);
        let centre = |r: [f32; 4]| [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5];
        for scale in [0.0, 0.25, 0.5, 1.0, 2.0] {
            let region = lens_region(d, scale);
            for (a, b) in centre(region.rect).into_iter().zip(centre(original.rect)) {
                assert!((a - b).abs() < 1e-6);
            }
            for (a, b) in centre(region.sample_transform).into_iter().zip(centre(original.sample_transform)) {
                assert!((a - b).abs() < 1e-6);
            }
            assert!((region.rect[2] - original.rect[2] * scale).abs() < 1e-6);
            assert!((region.sample_transform[2] - 2.0 * region.rect[2]).abs() < 1e-6);
            assert_eq!(region.opacity, original.opacity);
        }
    }
}
