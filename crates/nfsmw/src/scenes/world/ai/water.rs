//! Nearby actor tire spray, dust and leaves share the player's weather and authored surface groups.
use super::TrafficWorld;
use crate::audio::environment_context::EnvironmentMap;
use crate::scenes::world::{space, vehicle_effects::TireWaterEffects};
use blackbox_attrib::Database;
use blackbox_collision::CollisionWorld;
use glam::Vec3;
use nfsmw_data::vehicle_effects::{AxleScale, TireWaterData};
use std::collections::BTreeMap;

#[derive(Default)]
pub(super) struct Water {
    data: Option<TireWaterData>,
    actors: BTreeMap<u32, TireWaterEffects>,
}
pub(in crate::scenes::world) struct RainView<'a> {
    pub camera: Vec3,
    pub intensity: f32,
    pub water: Option<(blackbox_gfx::SurfaceWater, blackbox_gfx::RenderExperiments)>,
    pub environment: Option<&'a EnvironmentMap>,
    pub dt: f32,
}
impl TrafficWorld {
    pub(in crate::scenes::world) fn step_rain(
        &mut self,
        db: &Database,
        collision: &CollisionWorld,
        view: RainView<'_>,
    ) {
        if !view.dt.is_finite() || view.dt <= 0.0 {
            return;
        }
        self.drop_gone_actors();
        let data = self.water.data.get_or_insert_with(|| TireWaterData::read(db));
        for car in &self.cars {
            let near = car.position().distance_squared(view.camera) < 3600.0;
            let key = car.key();
            if !near && !self.water.actors.contains_key(&key) {
                continue;
            }
            let group = self.water.actors.entry(key).or_insert_with(|| {
                let mut group = TireWaterEffects::new(data.clone());
                group.scale = AxleScale::read(db, &car.name);
                group
            });
            let environment = view
                .environment
                .map(|map| map.at(Vec3::from_array(space::to_physics(car.position()))))
                .unwrap_or_default();
            group.surface_water = view.water;
            group.wet = (view.intensity > 0.0 || view.water.is_some_and(|v| v.0.dampness > 0.05))
                && !(environment.tunnel || environment.overpass || environment.garage || environment.dynamic);
            group.age(view.dt);
            if !near {
                group.disconnect();
                continue;
            }
            let (contacts, pose, velocity) = car.rain_contacts(collision);
            group.step(contacts, pose, velocity, view.dt);
        }
    }
    /// Forgets the actors of cars that left. Every car with an actor is one hit by the lookup, so the common frame, where
    /// none left, costs one lookup per car; a car that left makes the keys of the cars the retain checks.
    fn drop_gone_actors(&mut self) {
        let alive = self.cars.iter().filter(|car| self.water.actors.contains_key(&car.key())).count();
        if alive == self.water.actors.len() {
            return;
        }
        let mut keys: Vec<u32> = self.cars.iter().map(|car| car.key()).collect();
        keys.sort_unstable();
        self.water.actors.retain(|id, _| keys.binary_search(id).is_ok());
    }
    /// How much water the nearest car ahead throws at a camera, 0 to 1. It only counts while it rains.
    pub(in crate::scenes::world) fn lens_spray(&self, camera: Vec3, forward: Vec3) -> f32 {
        let from = |car: &super::AiCar| {
            let to = car.position() - camera;
            let distance = to.length();
            let ahead = ((to.dot(forward) / distance.max(0.1) - 0.85) / 0.1).clamp(0.0, 1.0);
            ahead * ((car.speed() - 10.0) / 25.0).clamp(0.0, 1.0) * ((18.0 - distance) / 8.0).clamp(0.0, 1.0)
        };
        self.cars.iter().map(from).fold(0.0, f32::max)
    }
    pub(in crate::scenes::world) fn rain_particles(
        &self,
        camera: Vec3,
        forward: Vec3,
        textures: &std::collections::HashMap<u32, (blackbox_gfx::TextureHandle, blackbox_gfx::BlendMode)>,
        quality: crate::settings::SmokeQuality,
        layer: &mut blackbox_gfx::EffectLayer,
    ) {
        for actor in self.water.actors.values() {
            actor.geometry(forward, textures, quality, layer);
            actor.spray_geometry(camera, forward, &mut layer.particles);
        }
    }
}
