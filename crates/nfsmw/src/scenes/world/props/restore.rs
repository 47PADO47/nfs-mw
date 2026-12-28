//! Putting every prop back as the world placed it, as a race is entered or restarted.
//! Spec: `docs/specs/prop-lifetime.md` ("Restoring every prop").

use super::PropWorld;

impl PropWorld {
    /// Restores every placed model: its body is back at its placement and asleep, the model is whole and shown, and
    /// the parts and debris it released are gone. Explosions in progress end. Sections that are not loaded forget
    /// what was broken in them, so they come back whole as well.
    pub fn restore_all(&mut self) {
        let placed: Vec<u32> = self.colliders.keys().copied().filter(|id| !self.fragments.contains_key(id)).collect();
        for id in placed {
            if let Some(collider) = self.colliders.get_mut(&id) {
                collider.collidable = true;
                if let (Some(body), Some(spec)) = (&mut collider.body, &collider.shape.dynamics) {
                    body.restore(spec);
                }
            }
            // A model that is reset gets a new owner, which orphans what it released.
            if let Some(model) = self.scenery.models.get_mut(&id).filter(|model| model.is_placed()) {
                model.reset();
            }
            self.regrid(id);
        }
        self.unsupported.clear();
        self.knocked.clear();
        self.live_lifetimes.clear();
        self.scenery.end_running();
        self.remove_orphaned_fragments();
        self.streaming.forget();
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::super::tests::placement;
    use super::*;

    /// A world with one section of props; the ids the world gave them, in the order asked.
    fn world_with(ids: &[u32]) -> (PropWorld, Vec<u32>) {
        let mut placed: Vec<_> =
            ids.iter().map(|&id| placement(id, Vec3::new(id as f32 * 10.0, 0.0, 0.0), 100.0, false, 0.0)).collect();
        let mut world = PropWorld::default();
        world.add_tile(0, &mut placed);
        (world, placed.iter().map(|placed| placed.prop_id).collect())
    }

    #[test]
    fn a_pushed_prop_and_a_hidden_model_are_back_in_place() {
        let (mut world, ids) = world_with(&[1, 2]);
        let home = world.colliders[&ids[0]].body.as_ref().unwrap().rigid.position;
        let body = world.colliders.get_mut(&ids[0]).unwrap().body.as_mut().unwrap();
        body.rigid.position += Vec3::new(3.0, 0.0, 4.0);
        body.moved = true;
        world.hide_model(ids[1]);
        world.knock(ids[0]);
        assert_eq!(world.knocked_count(), 1);

        world.restore_all();

        let body = world.colliders[&ids[0]].body.as_ref().unwrap();
        assert_eq!(body.rigid.position, home);
        assert!(!body.moved);
        assert_eq!(world.knocked_count(), 0);
        assert!(!world.hidden(ids[0]));
        assert!(world.colliders[&ids[1]].collidable);
        assert!(!world.scenery.models[&ids[1]].is_hidden());
    }

    #[test]
    fn a_section_that_was_unloaded_broken_comes_back_whole() {
        let (mut world, ids) = world_with(&[1]);
        world.hide_model(ids[0]);
        world.set_streaming_reset_locked(true);
        world.remove_tile(0);

        world.restore_all();

        let mut again = [placement(1, Vec3::new(10.0, 0.0, 0.0), 100.0, false, 0.0)];
        world.add_tile(0, &mut again);
        let id = again[0].prop_id;
        assert!(world.colliders[&id].collidable);
        assert!(!world.scenery.models[&id].is_hidden());
    }
}
