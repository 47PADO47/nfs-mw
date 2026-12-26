use super::*;
use crate::scenes::world::vehicle_effects::WaterContact;
use blackbox_collision::CollisionWorld;
impl AiCar {
    pub(in crate::scenes::world::ai) fn skid_contacts(
        &self,
        collision: &CollisionWorld,
    ) -> Option<[Option<crate::scenes::world::effects::Contact>; 4]> {
        if self.stand_in.active || self.nis_pose.is_some() || !self.sim.leaves_marks() {
            return None;
        }
        Some(self.sim.tire_contacts(collision))
    }

    pub(in crate::scenes::world::ai) fn rain_contacts(
        &self,
        collision: &CollisionWorld,
    ) -> ([Option<WaterContact>; 4], CarPose, Vec3) {
        (self.sim.water_contacts(self.sim.tire_contacts(collision)), self.sim.pose(), self.sim.effect_velocity())
    }
}

impl AiCar {
    pub(in crate::scenes::world::ai) fn smoke_body(
        &self,
        pose: &CarPose,
    ) -> Option<crate::scenes::world::effects::smoke_body::SmokeBody> {
        self.sim.smoke_body(pose)
    }

    pub(in crate::scenes::world::ai) fn staged_smoke(
        &self,
        collision: &CollisionWorld,
        effects: &mut crate::scenes::world::effects::TireEffects,
        dt: f32,
    ) {
        let Some(racer) = self.racer_id() else { return };
        effects.actor_smoke(racer, self.sim.tire_contacts(collision), self.sim.effect_velocity(), dt);
    }
}
