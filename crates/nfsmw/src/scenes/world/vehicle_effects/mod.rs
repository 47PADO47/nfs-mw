//! Stock collision sprites and experimental vehicle streaks; see docs/specs/.

mod body;
pub(in crate::scenes::world) mod body_rain;
pub(in crate::scenes::world) mod geometry;
mod particle;
mod pc_emitter;
#[cfg(test)]
mod pc_install_tests;
mod pc_particle;
pub(in crate::scenes::world) mod pc_sparks;
#[cfg(test)]
mod pc_tests;
mod sparks;
mod spray;
pub(in crate::scenes::world) mod sweep;
#[cfg(test)]
mod tests;
mod trails;
#[cfg(test)]
mod tuning_tests;
mod water;
pub(in crate::scenes::world) use water::WaterContact;
pub(in crate::scenes::world) use water::WaterEffects as TireWaterEffects;

use blackbox_gfx::EffectVertex;
use glam::Vec3;
use nfsmw_data::vehicle_effects::VisualEffectsData;

use super::drive::{CarPose, VisualContact};
use crate::settings::XenonEffects;
use sparks::Sparks;
use trails::Trails;

/// The strength of the high-speed view streaks at `speed` (m/s): the car trail's curve, 0 when it does not show.
pub fn streak_strength(speed: f32, nitrous: bool, tuning: &XenonEffects) -> f32 {
    tuning.trail_strength(speed.abs(), nitrous).unwrap_or(0.0)
}

pub struct VehicleEffects {
    pub(in crate::scenes::world) body_rain: body_rain::BodyRain,
    water: water::WaterEffects,
    data: VisualEffectsData,
    sparks: Sparks,
    trails: Trails,
    enabled: [bool; 2],
    body: Option<body::BodyClip>,
    pc: pc_sparks::PcSparks,
    style: crate::settings::SparkStyle,
    tuning: XenonEffects,
}

impl VehicleEffects {
    pub fn new(data: VisualEffectsData) -> Self {
        let mut water = water::WaterEffects::new(data.tire_water.clone());
        water.scale = data.axle_scale;
        Self {
            body_rain: Default::default(),
            water,
            data,
            sparks: Sparks::default(),
            trails: Trails::default(),
            enabled: [false; 2],
            body: None,
            pc: pc_sparks::PcSparks::default(),
            style: crate::settings::SparkStyle::OriginalPc,
            tuning: XenonEffects::default(),
        }
    }

    pub fn set_body(&mut self, pose: CarPose, bounds: nfsmw_data::car::physics::CarBounds) {
        self.body = body::BodyClip::new(pose, bounds);
    }
    pub fn set_surface_water(&mut self, water: Option<(blackbox_gfx::SurfaceWater, blackbox_gfx::RenderExperiments)>) {
        self.water.surface_water = water;
    }
    /// Dust, grass and leaves from the tires drift along with the `wind`, metres a second.
    pub fn set_wind(&mut self, wind: Vec3) {
        self.water.set_wind(wind);
    }
    pub fn set_rain(&mut self, wet: bool) {
        self.water.wet = wet;
    }
    pub(in crate::scenes::world) fn water_step(
        &mut self,
        contacts: [Option<WaterContact>; 4],
        pose: CarPose,
        velocity: Vec3,
        dt: f32,
    ) {
        self.water.step(contacts, pose, velocity, dt);
    }

    pub fn set_style(&mut self, style: crate::settings::SparkStyle) {
        if self.style == style {
            return;
        }
        self.style = style;
        self.sparks.clear();
        self.pc.clear();
    }

    /// The restored spark variant a mod gives (`XENON/<value>/profile.toml`), or `None` for the install's sparks. It plays in the
    /// Restored (Experimental) style only; the wind contrail and the view streaks have no variant.
    pub fn set_spark_variant(&mut self, variant: Option<std::sync::Arc<blackbox_modding::content::XenonProfile>>) {
        self.sparks.set_variant(variant);
    }

    /// Applies the caps now: the oldest particles above a lowered cap go.
    pub fn set_tuning(&mut self, tuning: XenonEffects) {
        if self.tuning == tuning {
            return;
        }
        self.tuning = tuning;
        self.sparks.truncate(tuning.max_sparks);
        self.trails.truncate(tuning.max_trails);
    }

    pub fn set_enabled(&mut self, sparks: bool, trails: bool) {
        self.enabled = [sparks, trails];
        if !sparks {
            self.sparks.clear();
            self.pc.clear();
        }
        if !trails {
            self.trails.clear();
        }
    }

    pub fn clear(&mut self) {
        self.body_rain.clear();
        self.water.clear();
        self.sparks.clear();
        self.pc.clear();
        self.trails.clear();
    }

    /// A reset or camera parking ends emission and disconnects old trail geometry.
    pub fn disconnect(&mut self) {
        self.water.disconnect();
        self.sparks.disconnect();
        self.pc.disconnect();
        self.trails.clear();
    }

    pub fn age(&mut self, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        self.sparks.age(dt);
        self.water.age(dt);
        self.pc.age(dt);
        self.trails.age(dt);
    }

    pub fn step(&mut self, contacts: &[VisualContact], pose: CarPose, velocity: Vec3, nitrous: bool, dt: f32) {
        if !finite_motion(pose, velocity, dt) {
            return;
        }
        self.sparks.age(dt);
        self.trails.age(dt);
        if self.enabled[0] {
            match self.style {
                crate::settings::SparkStyle::OriginalPc | crate::settings::SparkStyle::Enhanced => {} // Source-owned contact manager emits stock groups.
                crate::settings::SparkStyle::RestoredExperimental => {
                    self.sparks.emit(contacts, &self.data.collision, velocity, &self.tuning, dt)
                }
            }
        }
        if self.enabled[1] {
            self.trails.emit(self.data.trail, pose, velocity, nitrous, &self.tuning, dt);
        }
        self.pc.age(dt);
        self.water.age(dt);
    }

    /// A cutscene moves the car along its own track while the world stands still, so the trail ages by the scene's `dt`
    /// here and emits as the car moves at `velocity`. Only with `nis_contrails` and the speed trail on; the nitrous
    /// is not read, since a scene's car has no physics.
    pub fn cutscene_step(&mut self, pose: CarPose, velocity: Vec3, dt: f32) {
        if !self.enabled[1] || !self.tuning.nis_contrails || !finite_motion(pose, velocity, dt) {
            return;
        }
        self.trails.age(dt);
        self.trails.emit(self.data.trail, pose, velocity, false, &self.tuning, dt);
    }

    pub fn bounce(&mut self, world: &blackbox_collision::CollisionWorld, dt: f32) {
        self.sparks.bounce(world, dt);
    }

    pub fn geometry(&self, camera: Vec3, forward: Vec3, show_trails: bool, out: &mut Vec<EffectVertex>) {
        let start = out.len();
        self.sparks.geometry(camera, forward, self.body, out);
        if show_trails {
            self.trails.geometry(camera, forward, out);
        }
        self.take_shadows(&mut out[start..]);
    }

    pub fn glows(&self, camera: Vec3, forward: Vec3, out: &mut Vec<EffectVertex>) {
        let start = out.len();
        self.sparks.glows(camera, forward, self.body, out);
        self.take_shadows(&mut out[start..]);
    }

    /// With the `shadows` option the vertices ask the renderer for the sun's shadow (`EffectVertex::detail`); a renderer
    /// without it draws them lit.
    fn take_shadows(&self, vertices: &mut [EffectVertex]) {
        if !self.tuning.shadows {
            return;
        }
        for vertex in vertices {
            vertex.detail[1] = 1.0;
        }
    }

    pub fn spray(&self, camera: Vec3, forward: Vec3, out: &mut Vec<EffectVertex>) {
        self.water.spray_geometry(camera, forward, out);
    }

    pub fn textured(
        &self,
        forward: Vec3,
        textures: &std::collections::HashMap<u32, (blackbox_gfx::TextureHandle, blackbox_gfx::BlendMode)>,
        quality: crate::settings::SmokeQuality,
        layer: &mut blackbox_gfx::EffectLayer,
    ) {
        self.pc.geometry(forward, textures, &mut layer.textured);
        self.water.geometry(forward, textures, quality, layer);
    }

    pub fn status(&self) -> String {
        format!(
            "sparks {} ({}): {}/{} live, {} emitted; speed trails {} (experimental): {}/{} live, {} emitted; {}",
            self.enabled[0],
            self.style,
            self.pc.len() + self.sparks.len(),
            match self.style {
                crate::settings::SparkStyle::OriginalPc => 1024,
                _ => self.tuning.max_sparks,
            },
            self.pc.emitted + self.sparks.emitted,
            self.enabled[1],
            self.trails.len(),
            self.tuning.max_trails,
            self.trails.emitted,
            self.water.status(),
        )
    }
}

/// Whether a step of `dt` seconds for a car at `pose` moving at `velocity` can emit: finite, forward in time, and a
/// unit rotation.
fn finite_motion(pose: CarPose, velocity: Vec3, dt: f32) -> bool {
    dt.is_finite() && dt > 0.0 && velocity.is_finite() && pose.position.is_finite() && pose.rotation.is_normalized()
}
