//! Leaves and litter in the wind: where they may be, and how they are lit. What they do is `weather/windblown.rs`.
use blackbox_gfx::{EffectLayer, EffectVertex};
use glam::Vec3;

use super::super::WorldScene;
use super::super::local_lights::StreetGlow;
use super::rain::lamp_light;
use crate::scenes::world::space;
use crate::settings::SmokeQuality;

/// It marks a leaf for `windblown.wgsl`, and one more a scrap of paper. Well inside the range the shader takes: a number on its
/// edge falls out of it at every other pixel, by the rounding between the corners.
const LEAF_SEED: f32 = 4000.5;
/// A wet leaf sticks to the road: the share of them that a soaked one keeps.
const WET: f32 = 0.7;
/// From this wind on there are leaves about, of 0 to 1.
const FROM: f32 = 0.12;
/// The share of them at the cheaper level.
const FEW: f32 = 0.4;

/// The colours of leaves on the road in autumn.
const LEAVES: [[f32; 3]; 5] =
    [[0.36, 0.22, 0.11], [0.62, 0.42, 0.14], [0.52, 0.26, 0.10], [0.40, 0.36, 0.15], [0.24, 0.15, 0.09]];
const PAPER: [f32; 3] = [0.74, 0.73, 0.69];

/// The light on a leaf.
pub(super) struct LeafLight<'a> {
    pub to_sun: Vec3,
    /// How much of the sun comes through, 0 to 1.
    pub sun: f32,
    pub night: f32,
    pub lamps: &'a [StreetGlow],
}

impl LeafLight<'_> {
    fn on(&self, at: Vec3, normal: Vec3) -> Vec3 {
        let sky = Vec3::new(0.50, 0.54, 0.60) * (0.8 + 0.2 * normal.z.abs());
        // The sun shines through a leaf too.
        let sun = Vec3::new(0.85, 0.78, 0.66) * (self.sun * (0.25 + 0.75 * normal.dot(self.to_sun).abs()));
        let day = sky + sun;
        if self.night <= 0.0 {
            return day;
        }
        day.lerp(Vec3::new(0.10, 0.12, 0.17) + lamp_light(at, self.lamps) * 0.9, self.night)
    }
}

impl WorldScene {
    pub(in crate::scenes::world) fn step_windblown(&mut self, camera: Vec3, dt: f32) {
        let wind = ((self.city_weather.wind() - FROM) / (1.0 - FROM)).clamp(0.0, 1.0);
        let share = match self.smoke_quality {
            SmokeQuality::Standard => FEW,
            SmokeQuality::High => 1.0,
        };
        let amount = wind * share * (1.0 - WET * self.wet_road.water().dampness);
        let moving = self.players.lead().map_or(Vec3::ZERO, |drive| {
            drive.render_pose().transform().x_axis.truncate().normalize_or_zero() * drive.speed()
        });
        // Low over the road there is less of it. A puff is gone in two seconds: with less than this it hardly gets anywhere.
        let drift = self.rain.wind() * (0.7 * wind);
        if let Some(drive) = self.players.lead_mut() {
            drive.effects.set_wind(drift);
            drive.vehicle_effects.set_wind(drift);
        }
        let (map, collision) = (self.audio_environment.as_ref(), self.residency.collision());
        self.city_weather.windblown.step(dt, (amount, self.rain.wind()), (camera, moving), |x, y, from, to| {
            let z = space::ground_below(collision, x, y, from, to)?;
            let over = map.map(|map| map.at(Vec3::from_array(space::to_physics(Vec3::new(x, y, z + 0.5)))));
            let covered = over.is_some_and(|over| over.tunnel || over.garage || over.dynamic);
            (!covered).then_some(z)
        });
    }

    pub(super) fn windblown_effects(&self, light: &LeafLight<'_>, out: &mut Vec<EffectVertex>) {
        for scrap in self.city_weather.windblown.scraps() {
            let own = scrap.own;
            let colour = match scrap.paper {
                true => Vec3::from_array(PAPER) * (0.8 + 0.2 * own),
                false => Vec3::from_array(LEAVES[(own * 4.99) as usize]) * (0.8 + 0.5 * (own * 23.0).fract()),
            };
            let normal = scrap.turn * Vec3::Z;
            let lit = (colour * light.on(scrap.at, normal)).min(Vec3::ONE).extend(scrap.opacity());
            let colour = (lit * 255.0).to_array().map(|channel| channel as u8);
            let width = if scrap.paper { 0.75 } else { 0.62 };
            let (along, across) = (scrap.turn * Vec3::X * scrap.size, scrap.turn * Vec3::Y * scrap.size * width);
            let at = scrap.at;
            let corners = [at - along - across, at + along - across, at + along + across, at - along + across];
            let kind = LEAF_SEED + f32::from(u8::from(scrap.paper));
            EffectLayer::particle_quad_uv(out, corners, colour, [own, -kind], [[-1.0; 2], [1.0; 2]]);
        }
    }
}
