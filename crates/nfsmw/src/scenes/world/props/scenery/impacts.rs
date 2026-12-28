//! Scenery reactions are addressed to the system for the contact type.
//! See docs/specs/prop-contacts.md.
use super::{PropWorld, QueueMode, SceneryEvents, Stimulus, vlt_hash};

const SPEED_SCALE: f32 = 0.022_369_863;
const LEVELS: [&str; 7] = ["IMPACT_1", "IMPACT_2", "IMPACT_3", "IMPACT_4", "IMPACT_5", "IMPACT_6", "IMPACT_7"];

impl PropWorld {
    /// The other body is a vehicle only when its player flag is present.
    pub(in crate::scenes::world::props) fn contact_event(
        &mut self,
        id: u32,
        was_attached: bool,
        closing: f32,
        impulse: f32,
        player: Option<bool>,
    ) {
        let Some(body) = self.colliders.get(&id).and_then(|c| c.body.as_ref()) else { return };
        if was_attached && !body.attached {
            self.enqueue(id, vlt_hash("WORLD_DETACHED"));
        }
        if closing < 1.0 {
            return;
        }
        let Some(model) = self.scenery.models.get_mut(&id) else { return };
        model.triggered = true;
        if model.key == 0 {
            return;
        }
        let strength = impulse * SPEED_SCALE;
        self.scenery.impact(id, "OBJECT_COLLISION", strength);
        if player == Some(true) {
            self.scenery.impact(id, "PLAYER_COLLISION", strength);
        }
        if player.is_some() {
            self.scenery.impact(id, "VEHICLE_COLLISION", strength);
        }
    }
}

impl SceneryEvents {
    pub(in crate::scenes::world::props) fn surface_hit(&mut self, id: u32, ground: bool, closing: f32) {
        if closing < 1.0 || self.models.get(&id).is_none_or(|m| m.key == 0) {
            return;
        }
        let (system, scale) = match ground {
            true => ("GROUND_COLLISION", 0.1),
            false => ("WORLD_COLLISION", SPEED_SCALE),
        };
        self.impact(id, system, closing * scale);
    }

    fn impact(&mut self, id: u32, name: &str, strength: f32) {
        let system = vlt_hash(name);
        let Some(model) = self.models.get(&id) else { return };
        if let Some(seq) = &model.sequence
            && !seq.package.engines[seq.engine].systems.contains_key(&system)
        {
            return;
        }
        let count = 1 + (6.0 * strength.clamp(0.0, 1.0)) as usize;
        for level in &LEVELS[..count] {
            self.pending.push_back(Stimulus {
                id,
                system: Some(system),
                stimulus: vlt_hash(level),
                mode: QueueMode::Allow,
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::world::props::tests::placement;
    use glam::Vec3;
    #[test]
    fn repeat_contacts_reach_their_own_system_in_order() {
        let mut world = PropWorld::default();
        let mut p = placement(72, Vec3::ZERO, 100.0, false, 0.0);
        world.add_tile(0, std::slice::from_mut(&mut p));
        let id = p.prop_id;
        world.scenery.models.get_mut(&id).unwrap().key = 1;
        world.contact_event(id, true, 40.0, 21.65, Some(true));
        world.contact_event(id, false, 20.0, 14.33, None);
        world.scenery.surface_hit(id, true, 0.9);
        world.scenery.surface_hit(id, true, 10.0);
        let mut pending = world.scenery.pending.into_iter();
        assert_eq!(pending.next().unwrap().stimulus, vlt_hash("WORLD_DETACHED"));
        for (name, count) in [
            ("OBJECT_COLLISION", 3),
            ("PLAYER_COLLISION", 3),
            ("VEHICLE_COLLISION", 3),
            ("OBJECT_COLLISION", 2),
            ("GROUND_COLLISION", 7),
        ] {
            for level in &LEVELS[..count] {
                let sent = pending.next().unwrap();
                assert_eq!(sent.system, Some(vlt_hash(name)));
                assert_eq!(sent.stimulus, vlt_hash(level));
            }
        }
        assert!(pending.next().is_none());
    }
}
