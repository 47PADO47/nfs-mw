//! Stable vehicle keys share one shelter estimate across bodywork, wheels and views.
use blackbox_collision::{CollisionWorld, RayOptions};
use blackbox_gfx::Instance;
use glam::Vec3;
use std::collections::HashMap;

#[derive(Default)]
pub(super) struct CarEnvironment {
    pub enabled: bool,
    cars: HashMap<u32, Sample>,
    enclosures: Vec<blackbox_roads::TrackZone>,
}

struct Sample {
    time: f32,
    occlusion: f32,
}

impl CarEnvironment {
    pub fn from_zones(zones: Option<&blackbox_roads::TrackZones>) -> Self {
        let enclosures = zones
            .into_iter()
            .flat_map(|track| &track.zones)
            .filter(|zone| matches!(zone.kind, 3 | 7))
            .cloned()
            .collect();
        Self { enclosures, ..Default::default() }
    }

    pub fn apply(&mut self, now: f32, world: &CollisionWorld, probe: Option<Vec3>, instances: &mut [Instance]) {
        if !self.enabled {
            self.cars.clear();
            return;
        }
        self.cars.retain(|_, sample| now - sample.time < 0.5);
        let lead = super::keys::car_part(super::keys::PLAYER_CAR, 0).parts().0;
        let probe_shelter = probe.map_or(0.0, |at| self.sample(now, world, lead, at));
        for instance in instances {
            let group = instance.key.parts().0;
            if !super::keys::is_car(group) {
                continue;
            }
            let blocked = self.sample(now, world, group, instance.transform.w_axis.truncate());
            // A sheltered capture under-lights remote cars that can see the sky.
            let exposure_gain = 0.6 * (probe_shelter - blocked).max(0.0);
            instance.environment_occlusion = blocked - exposure_gain;
        }
    }

    /// Whether a tunnel or a roof lies over `at` (render space), so nothing in the sky can light it.
    pub fn covered(&self, world: &CollisionWorld, at: Vec3) -> bool {
        let origin = Vec3::from_array(super::space::to_physics(at));
        let start = origin + Vec3::Y * 0.8;
        let opts = RayOptions { skip_groups: true, ..Default::default() };
        enclosed(&self.enclosures, origin)
            || world.ray_cast(start.to_array(), (start + Vec3::Y * 22.0).to_array(), &opts).is_some()
    }

    fn sample(&mut self, now: f32, world: &CollisionWorld, group: u32, at: Vec3) -> f32 {
        let origin = Vec3::from_array(super::space::to_physics(at));
        let measure = || {
            let floor = match enclosed(&self.enclosures, origin) {
                true => 0.45,
                false => 0.0,
            };
            shelter(world, origin).max(floor)
        };
        let sample = self.cars.entry(group).or_insert_with(|| Sample { time: now, occlusion: measure() });
        let dt = now - sample.time;
        if dt < 1.0 / 30.0 {
            return sample.occlusion;
        }
        let target = measure();
        let rate = match target > sample.occlusion {
            true => 12.0,
            false => 6.0,
        };
        sample.occlusion += (target - sample.occlusion) * (1.0 - (-rate * dt).exp());
        sample.time = now;
        sample.occlusion
    }
}

/// Whether `origin` (physics space) is inside one of the track's own tunnel zones.
fn enclosed(zones: &[blackbox_roads::TrackZone], origin: Vec3) -> bool {
    let point = blackbox_roads::to_zone_space(origin);
    zones.iter().any(|zone| (zone.elevation == 0.0 || origin.y <= zone.elevation) && zone.contains(point))
}

fn shelter(world: &CollisionWorld, origin: Vec3) -> f32 {
    let start = origin + Vec3::Y * 0.8;
    let opts = RayOptions { skip_groups: true, ..Default::default() };
    let mut blocked = 0.0;
    for (x, z) in [(0., 0.), (1., 0.), (-1., 0.), (0., 1.), (0., -1.), (1., 1.), (-1., 1.), (1., -1.), (-1., -1.)] {
        let end = start + Vec3::new(x, 1., z).normalize() * 22.;
        if let Some(hit) = world.ray_cast(start.to_array(), end.to_array(), &opts) {
            blocked += 1.0 - hit.t * hit.t;
        }
    }
    0.78 * blocked / 9.0
}

#[cfg(test)]
mod tests {
    use super::shelter;
    use blackbox_collision::{Article, CollisionPack, CollisionWorld, Instance, PackedVert, Strip};
    use glam::Vec3;
    fn roof() -> CollisionWorld {
        let verts = [(-1280, -1280), (1280, -1280), (-1280, 1280), (1280, 1280)]
            .into_iter()
            .map(|(x, z)| PackedVert { x, y: 0, z, surface: 0, flags: 0 })
            .collect();
        let article = Article {
            strips: vec![Strip { center: [0.0; 3], radius: 15.0, flags: 2, verts }],
            barriers: vec![],
            surfaces: vec![123],
            intermediate_object: 0,
            flags: 0,
        };
        let instance = Instance {
            row_x: [1.0, 0.0, 0.0],
            row_z: [0.0, 0.0, 1.0],
            half_width: 10.0,
            half_length: 10.0,
            translation: [0.0, -5.0, 0.0],
            radius: 15.0,
            half_height: 1.0,
            iter_stamp: 0,
            flags: 0,
            group: 0,
            article: 0,
        };
        let mut world = CollisionWorld::new(None);
        world.insert(CollisionPack { section: 7, instances: vec![instance], articles: vec![article], objects: vec![] });
        world
    }

    #[test]
    fn a_tunnel_without_a_collision_ceiling_keeps_its_authored_shelter() {
        use blackbox_roads::{TrackZone, TrackZones};
        use glam::Vec2;
        let min = Vec2::splat(-10.0);
        let max = Vec2::splat(10.0);
        let tunnel = TrackZone {
            kind: 3,
            position: Vec2::ZERO,
            direction: Vec2::X,
            elevation: 4.0,
            visit_info: 0,
            data: [0; 4],
            bbox_min: min,
            bbox_max: max,
            polygon: vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)],
        };
        let mut environment = super::CarEnvironment::from_zones(Some(&TrackZones { zones: vec![tunnel] }));
        let world = CollisionWorld::default();
        assert_eq!(environment.sample(0.0, &world, 1, Vec3::ZERO), 0.45);
        assert_eq!(environment.sample(0.0, &world, 2, Vec3::Z * 6.0), 0.0);
        assert_eq!(environment.sample(0.0, &world, 3, Vec3::X * 12.0), 0.0);
        assert!(environment.covered(&world, Vec3::ZERO));
        assert!(!environment.covered(&world, Vec3::Z * 6.0), "on top of the tunnel");
        assert!(!environment.covered(&world, Vec3::X * 12.0), "beside it");
    }

    #[test]
    fn roof_blocks_only_the_vehicle_below_it() {
        let world = roof();
        assert!(shelter(&world, Vec3::ZERO) > 0.5);
        assert_eq!(shelter(&world, Vec3::X * 50.0), 0.0);
        assert_eq!(shelter(&world, Vec3::Y * 6.0), 0.0);
        let environment = super::CarEnvironment::default();
        assert!(environment.covered(&world, Vec3::ZERO));
        assert!(!environment.covered(&world, Vec3::X * 50.0));
    }
    #[test]
    fn cars_start_at_their_own_exposure_and_adapt_when_they_move() {
        use blackbox_gfx::{Instance, MeshHandle};
        use glam::Mat4;
        let world = roof();
        let outside = Vec3::X * 50.0;
        let car = |id, at| {
            Instance::keyed(MeshHandle::from_raw(0), Mat4::from_translation(at), super::super::keys::car_part(id, 0))
        };
        let mut cars = [car(0, outside), car(1, Vec3::ZERO)];
        let mut environment = super::CarEnvironment { enabled: true, ..Default::default() };
        environment.apply(0.0, &world, Some(outside), &mut cars);
        let enclosed = cars[1].environment_occlusion;
        assert!(enclosed > 0.5);
        assert_eq!(cars[0].environment_occlusion, 0.0);
        cars[1].transform = Mat4::from_translation(outside);
        environment.apply(0.05, &world, Some(outside), &mut cars);
        assert!((0.0..enclosed).contains(&cars[1].environment_occlusion));
        let mut swapped = [car(0, Vec3::ZERO), car(1, outside)];
        environment.cars.clear();
        environment.apply(1.0, &world, Some(Vec3::ZERO), &mut swapped);
        assert!(swapped[1].environment_occlusion < 0.0);
    }
}

#[cfg(test)]
mod installed_cost;
