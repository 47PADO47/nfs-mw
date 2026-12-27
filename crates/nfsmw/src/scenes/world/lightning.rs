//! Lightning in the world: the light it throws on the scene, the bolt, and the thunder it asks for (`docs/lightning.md`).
use blackbox_gfx::EffectVertex;
use glam::Vec3;

use super::WorldScene;
use crate::audio::Thunderclap;
use crate::settings::{EnhancedWeather, WeatherMode};
use crate::weather::lightning::{BASE, Channel, Lightning, Strike, storms};

/// The bolt is drawn at most this far away, smaller, so what stands in front of the horizon still hides it.
const DRAWN_AT: f32 = 1200.0;
const COLOUR: Vec3 = Vec3::new(0.62, 0.74, 1.0);

#[derive(Default)]
pub(super) struct Storm {
    lightning: Lightning,
    clap: Thunderclap,
    enabled: bool,
    calm: bool,
    /// The viewer is under a bridge or in a tunnel, where little of the light comes.
    covered: bool,
}

impl Storm {
    /// The original's weather keeps its own thunder and has no lightning; only a strike by command shows there.
    fn step(&mut self, options: EnhancedWeather, rain: f32, forward: Vec3, dt: f32) {
        let enabled = options.lightning && options.mode != WeatherMode::Original;
        if !options.lightning || (self.enabled && !enabled) {
            self.lightning.clear();
        }
        self.enabled = enabled;
        self.calm = options.reduced_flashes;
        let rain = if enabled { rain } else { 0.0 };
        let thunder = self.lightning.step(rain, forward, dt).filter(|_| enabled);
        if let Some(thunder) = thunder {
            let number = self.clap.number.wrapping_add(1);
            self.clap = Thunderclap { number, cloud: thunder.cloud, close: thunder.close, gain: thunder.gain };
        }
    }

    /// The brightest strike of the moment and its level, 0 to 1.
    fn flash(&self) -> Option<(&Strike, f32)> {
        let lit = self.lightning.shown().map(|strike| (strike, strike.level(self.calm)));
        lit.max_by(|a, b| a.1.total_cmp(&b.1)).filter(|(_, level)| *level > 0.002)
    }

    fn level(&self) -> f32 {
        self.flash().map_or(0.0, |(_, level)| level)
    }

    /// The light a flash adds to every side of things, on top of the daylight or the night.
    pub fn ambient(&self) -> Vec3 {
        let reach = if self.covered { 0.25 } else { 1.0 };
        COLOUR * 0.55 * reach * self.level()
    }

    /// How much brighter the air between the viewer and the city gets; by day it is bright already.
    pub fn haze(&self, night: f32) -> f32 {
        1.0 + (0.3 + 0.9 * night.clamp(0.0, 1.0)) * self.level()
    }

    /// What the clouds of a storm leave of the brightness of the sky, against which its bolts stand out.
    pub fn gloom(&self, rain: f32) -> f32 {
        if !self.enabled {
            return 1.0;
        }
        1.0 - 0.7 * ((rain - 0.5) * 2.0).clamp(0.0, 1.0)
    }

    /// For the sky: the direction of the flash and its level.
    pub fn sky(&self) -> [f32; 4] {
        self.flash().map_or([0.0; 4], |(strike, level)| strike.direction.extend(level).to_array())
    }

    /// Whether a strike is on. Reflections kept between frames are renewed when this changes.
    pub fn striking(&self) -> bool {
        self.lightning.shown().next().is_some()
    }

    /// The thunder that lightning asked for last, while lightning and not the original's timer decides about it.
    pub fn thunder(&self, rain: f32) -> Option<Thunderclap> {
        (self.enabled && (storms(rain) || self.lightning.shown().next().is_some())).then_some(self.clap)
    }

    pub fn draw(&self, camera: Vec3, out: &mut Vec<EffectVertex>) {
        for strike in self.lightning.shown() {
            let level = strike.level(self.calm);
            if level < 0.02 {
                continue;
            }
            let scale = (DRAWN_AT / strike.distance).min(1.0);
            let foot = camera + strike.direction * strike.distance * scale - Vec3::Z * 40.0 * scale;
            let near = (1500.0 / strike.distance).clamp(0.45, 1.4);
            for channel in &strike.bolt {
                let line = Line { foot, scale, half: strike.distance * scale * 0.011 * near * channel.width, level };
                line.draw(channel, camera, out);
            }
        }
    }
}

struct Line {
    foot: Vec3,
    scale: f32,
    /// Half the width of the glow, metres; the core is a tenth of it.
    half: f32,
    level: f32,
}

impl Line {
    fn draw(&self, channel: &Channel, camera: Vec3, out: &mut Vec<EffectVertex>) {
        let points = &channel.points;
        let last = points.len() - 1;
        let ends = |index: usize| {
            let at = self.foot + points[index] * self.scale;
            let along = points[(index + 1).min(last)] - points[index.saturating_sub(1)];
            let side = along.cross(at - camera).normalize_or_zero() * self.half;
            // The cloud swallows the top, and a fork dies out.
            let cloud = ((BASE - points[index].z) / (BASE * 0.25)).clamp(0.0, 1.0);
            let fork = match channel.width < 1.0 {
                true => 1.0 - index as f32 / last as f32,
                false => 1.0,
            };
            let vertex = |across: f32| EffectVertex {
                position: (at + side * (across * 2.0 - 1.0)).to_array(),
                color: [200, 216, 255, (255.0 * cloud * fork) as u8],
                uv: [across, 0.0],
                detail: [7.0 * self.level, -1.0],
            };
            [vertex(0.0), vertex(1.0)]
        };
        for index in 0..last {
            let ([a, b], [c, d]) = (ends(index), ends(index + 1));
            out.extend([a, b, d, a, d, c]);
        }
    }
}

impl WorldScene {
    pub(super) fn step_lightning(&mut self, forward: Vec3, dt: f32) {
        self.storm.covered = self.wet_road.sheltered;
        self.storm.step(self.weather(), self.rain.visible_intensity(), forward, dt);
    }

    /// A strike now, straight ahead of the camera.
    pub(super) fn strike_lightning(&mut self) -> Result<String, String> {
        if !self.tuning.weather.lightning {
            return Err("lightning is switched off".to_owned());
        }
        let forward = self.gameplay_lens(self.physics_aspect).forward;
        self.storm.lightning.strike_ahead(forward);
        Ok("Environment: lightning".to_owned())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_originals_weather_has_no_lightning_and_keeps_its_own_thunder() {
        let mut options = EnhancedWeather { mode: WeatherMode::Original, lightning: true, ..Default::default() };
        let mut storm = Storm::default();
        let struck = |storm: &mut Storm, options, seconds: usize| {
            (0..seconds * 10).any(|_| {
                storm.step(options, 1.0, Vec3::X, 0.1);
                storm.striking()
            })
        };
        assert!(!struck(&mut storm, options, 600));
        assert_eq!((storm.thunder(1.0), storm.clap.number), (None, 0));
        storm.lightning.strike_ahead(Vec3::X);
        assert!(struck(&mut storm, options, 1), "a strike by command still shows");
        (0..60).for_each(|_| storm.step(options, 1.0, Vec3::X, 0.1));
        assert!(!storm.striking());
        assert_eq!(storm.clap.number, 0, "and has no thunder");
        options.mode = WeatherMode::Storm;
        assert!(struck(&mut storm, options, 600));
        // The sound of the farthest strike takes 18 seconds.
        (0..200).for_each(|_| storm.step(options, 1.0, Vec3::X, 0.1));
        assert!(storm.thunder(1.0).is_some_and(|clap| clap.number > 0));
        options.mode = WeatherMode::Original;
        assert!(!struck(&mut storm, options, 600), "going back to the original ends it at once");
        assert_eq!(storm.thunder(1.0), None);
    }

    #[test]
    fn a_strike_lights_the_scene_and_draws_a_bolt_then_leaves_everything_as_it_was() {
        let mut storm = Storm { enabled: true, ..Default::default() };
        assert_eq!((storm.ambient(), storm.haze(1.0), storm.sky()), (Vec3::ZERO, 1.0, [0.0; 4]));
        assert_eq!(storm.thunder(0.3), None, "the original's own thunder below a storm");
        assert_eq!((storm.gloom(0.5), storm.gloom(1.0) < 0.7), (1.0, true), "only a storm darkens the sky");
        storm.lightning.strike_ahead(Vec3::X);
        assert!(storm.haze(0.0) < storm.haze(1.0));
        let mut vertices = Vec::new();
        storm.draw(Vec3::ZERO, &mut vertices);
        assert!(vertices.len() > 300 && vertices.len() % 6 == 0);
        assert!(vertices.iter().all(|vertex| vertex.position.iter().all(|value| value.is_finite())));
        assert!(storm.ambient().z > 0.4 && storm.sky()[3] > 0.8 && storm.striking());
        let open = storm.ambient();
        storm.covered = true;
        assert!(storm.ambient().z < open.z * 0.5, "a tunnel stays dark");
        for _ in 0..600 {
            storm.lightning.step(0.0, Vec3::X, 1.0 / 60.0);
        }
        assert_eq!((storm.ambient(), storm.sky(), storm.striking()), (Vec3::ZERO, [0.0; 4], false));
    }
}
