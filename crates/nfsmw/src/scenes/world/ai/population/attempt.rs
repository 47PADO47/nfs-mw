//! One attempt of the traffic manager to add a car: a place on the road first, then the type, then a vehicle for it.
//! Spec: `docs/specs/traffic-race-population.md` section 3.

use blackbox_collision::CollisionWorld;
use glam::Vec3;
use nfsmw_data::car::physics::SurfaceTable;

use super::{Cars, ModelRequest};
use crate::scenes::world::ai::population_stats::Rejection;
use crate::scenes::world::ai::spawn::Pick;
use crate::scenes::world::ai::{Focus, Patterns, TrafficWorld};

impl TrafficWorld {
    /// Tries to add one car. The place is probed before the type is chosen, so a failed probe leaves the type cursor.
    pub(super) fn add_traffic(&mut self, focus: Focus, collision: &CollisionWorld, surfaces: &SurfaceTable) {
        let Some(pattern) = self.patterns.as_ref().and_then(Patterns::current).cloned() else { return };
        let (slots, fill) = (self.target as u32, self.policy.common_fill);
        let others = self.other_slots(focus) as u32;
        // The probe consumes its own draws even on ticks when no type is ready.
        let Some(site) = self.find_site(false, focus, collision) else { return };
        let census = Cars { cars: &self.cars, models: &self.models, others };
        let Some(pick) = self.timers.next_population(&pattern.rules, slots, &census, fill) else { return };
        let name = pattern.rules[pick].name.clone();
        let Some(scheduled) = self.models.iter().position(|m| m.name.eq_ignore_ascii_case(&name)) else {
            self.request(ModelRequest::Traffic(name));
            return;
        };
        let model = self.trim_for_lane(scheduled, site.position(), focus);
        if !self.has_room(model, &site, focus) {
            return;
        }
        let model_name = self.models[model].name.clone();
        let car_slots = 1 + usize::from(self.models[model].trailer.is_some());
        let native = self.native_instances();
        if native {
            let active = self.traffic_slots(focus);
            if !self.instances.take(&model_name, car_slots, active, self.target, pattern.spawn_time) {
                self.reject(Rejection::Instance);
                return;
            }
        }
        if !self.stand(Pick::Traffic(model), site, pattern.cruise, collision, surfaces) {
            if native {
                self.instances.park(&model_name, car_slots, self.target);
            }
            return;
        }
        self.timers.spawned(&pattern.rules, &name);
        if model != scheduled {
            self.timers.spawned(&pattern.rules, &model_name);
            self.population_stats.trim_substitutions += 1;
        }
    }

    /// Keep the scheduled family and all of its population limits when exchanging two paint/trim variants.
    fn trim_for_lane(&self, scheduled: usize, at: Vec3, focus: Focus) -> usize {
        let model = &self.models[scheduled];
        let Some(family) = self.trims.of(&model.name) else { return scheduled };
        let nearby = |name: &str| {
            self.cars.iter().any(|car| {
                car.name.eq_ignore_ascii_case(name) && car.physics_position().distance_squared(at) <= 85.0_f32.powi(2)
            })
        };
        if model.trailer.is_some() || !nearby(&model.name) {
            return scheduled;
        }
        let Some(pattern) = self.patterns.as_ref().and_then(Patterns::current) else { return scheduled };
        let census = Cars { cars: &self.cars, models: &self.models, others: self.other_slots(focus) as u32 };
        let index =
            self.timers.alternate(&pattern.rules, self.target as u32, &census, self.policy.common_fill, |name| {
                family.iter().any(|id| id.eq_ignore_ascii_case(name))
                    && !nearby(name)
                    && self.models.iter().any(|model| model.name.eq_ignore_ascii_case(name) && model.trailer.is_none())
            });
        let Some(rule) = index.map(|i| &pattern.rules[i]) else { return scheduled };
        self.models.iter().position(|m| m.name.eq_ignore_ascii_case(&rule.name)).unwrap_or(scheduled)
    }
}
