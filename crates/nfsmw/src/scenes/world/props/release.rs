//! Releasing a placed model restores its placement, unless that placement stood on a structure that is still
//! destroyed. Spec: `docs/specs/prop-lifetime.md` ("Placements on destroyed structures").

use super::PropWorld;
use blackbox_scene::Aabb;

/// How far apart two placement boxes may be and still count as touching (metres).
const TOUCH: f32 = 0.25;
/// How far above the supporting model's base a placement must start to count as resting on it (metres). Props
/// that stand on the same ground beside the model start at about its base and are not affected.
const ABOVE_BASE: f32 = 0.5;
/// How far a supporting placement may have been pushed and still hold what rested on it (metres).
const STILL_IN_PLACE: f32 = 0.5;

impl PropWorld {
    /// A disappearing base does not necessarily contact the loose props it carries.
    /// Without a wake-up, those props can stay asleep in mid-air indefinitely.
    pub(super) fn wake_above(&mut self, base: u32) {
        use blackbox_vehicle::rigid_body::BodyState;
        let Some(support) = self.colliders.get(&base).map(|c| c.original_bounds) else { return };
        let mut loose = Vec::new();
        for (&id, model) in &self.scenery.models {
            if !model.is_placed() || model.is_hidden() {
                continue;
            }
            let Some(c) = self.colliders.get(&id) else { continue };
            let (Some(b), Some(spec)) = (&c.body, &c.shape.dynamics) else { continue };
            if b.attached
                || spec.immobile
                || b.lifetime.sinking
                || b.rigid.state != BodyState::Asleep
                || b.displacement() > STILL_IN_PLACE
                || !rests_on(&c.original_bounds, &support)
            {
                continue;
            }
            if !self.missing_supports(id).is_empty() {
                loose.push(id);
            }
        }
        for id in loose {
            let Some(c) = self.colliders.get_mut(&id) else { continue };
            let (Some(b), Some(spec)) = (&mut c.body, &c.shape.dynamics) else { continue };
            b.moved = true;
            b.rigid.wake();
            b.lifetime.activate(spec);
            super::lifetime::track_lifetime(&mut self.live_lifetimes, id);
        }
    }

    /// A support may still be falling when the object above it finishes its own lifetime.
    pub(super) fn release_placement(&mut self, id: u32) {
        let supports = self.missing_supports(id);
        if !supports.is_empty() {
            self.unsupported.insert(id, supports);
            self.hide_model(id);
            return;
        }
        self.restore_placement(id);
        self.retry_unsupported();
    }

    /// The base of every support is strictly lower. A sign cannot stand on a lamp
    /// that itself hangs above a missing roof. A second intact base still counts.
    fn missing_supports(&self, id: u32) -> Vec<u32> {
        let Some(own) = self.colliders.get(&id).map(|c| c.original_bounds) else { return Vec::new() };
        let mut supports = Vec::new();
        let mut direct = false;
        for (&other, model) in &self.scenery.models {
            let Some(c) = self.colliders.get(&other) else { continue };
            if !model.is_placed() || !rests_on(&own, &c.original_bounds) {
                continue;
            }
            // A lamp beside a sign can be within the mounting tolerance without
            // supporting it. Prefer direct footprint overlap whenever available.
            let below = (0..2)
                .all(|axis| own.min[axis] < c.original_bounds.max[axis] && own.max[axis] > c.original_bounds.min[axis]);
            if direct && !below {
                continue;
            }
            if below && !direct {
                direct = true;
                supports.clear();
            }
            supports.push(other);
        }
        if supports.iter().any(|&other| self.standing(other)) {
            return Vec::new();
        }
        supports
    }

    fn standing(&self, id: u32) -> bool {
        self.scenery.models.get(&id).is_some_and(|m| !m.is_hidden())
            && self.colliders.get(&id).is_some_and(|c| {
                c.body.as_ref().is_none_or(|b| {
                    b.displacement() <= STILL_IN_PLACE
                        && (!b.moved || b.rigid.state == blackbox_vehicle::rigid_body::BodyState::Asleep)
                })
            })
            && self.missing_supports(id).is_empty()
    }

    /// Check only deferred placements, on restoration or tile arrival. A restored lamp can itself
    /// support a sign. Each successful pass removes at least one entry.
    pub(super) fn retry_unsupported(&mut self) {
        while let Some((&id, _)) =
            self.unsupported.iter().find(|(_, supports)| supports.iter().any(|&other| self.standing(other)))
        {
            self.restore_placement(id);
            self.regrid(id);
        }
    }

    fn restore_placement(&mut self, id: u32) {
        self.unsupported.remove(&id);
        let Some(collider) = self.colliders.get_mut(&id) else { return };
        if let (Some(body), Some(spec)) = (&mut collider.body, &collider.shape.dynamics) {
            body.restore(spec);
        }
        self.reset_model(id);
    }
}

/// Whether a placement with world box `own` rests on, or hangs from, the placement with box `support` (render
/// space, z up): the boxes touch and `own` starts above the support's base.
pub(super) fn rests_on(own: &Aabb, support: &Aabb) -> bool {
    if own.is_empty() || support.is_empty() || own.min.z < support.min.z + ABOVE_BASE {
        return false;
    }
    (0..3).all(|axis| own.min[axis] <= support.max[axis] + TOUCH && own.max[axis] >= support.min[axis] - TOUCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn aabb(min: [f32; 3], max: [f32; 3]) -> Aabb {
        Aabb::new(min, max)
    }

    #[test]
    fn a_lamp_on_a_booth_roof_rests_on_it_and_a_cone_beside_it_does_not() {
        let booth = aabb([0.0, 0.0, 0.0], [2.0, 2.0, 3.0]);
        assert!(rests_on(&aabb([0.5, 0.5, 3.0], [1.5, 1.5, 4.0]), &booth), "on the roof");
        assert!(rests_on(&aabb([2.1, 0.5, 2.0], [6.0, 1.0, 2.5]), &booth), "an arm hung from its side");
        assert!(!rests_on(&aabb([2.1, 0.5, 0.0], [2.6, 1.0, 0.8]), &booth), "a cone on the same ground");
        assert!(!rests_on(&aabb([3.0, 0.5, 3.0], [4.0, 1.5, 4.0]), &booth), "a lamp over the next lane");
        assert!(!rests_on(&Aabb::EMPTY, &booth));
        assert!(!rests_on(&booth, &Aabb::EMPTY));
    }

    fn stacked() -> (PropWorld, [u32; 3]) {
        use super::super::tests::placement;
        let mut props = [0, 1, 2].map(|i| {
            let z = i as f32;
            let mut p = placement(75 - i, glam::Vec3::Y * (z + 0.5), 100.0, false, 0.0);
            p.bounds = aabb([-0.5, -0.5, z], [0.5, 0.5, z + 1.0]);
            p
        });
        let mut world = PropWorld::default();
        world.add_tile(1, &mut props);
        let ids = props.map(|p| p.prop_id);
        for id in ids {
            let b = world.colliders.get_mut(&id).unwrap().body.as_mut().unwrap();
            b.moved = true;
            b.rigid.position.x += 4.0;
            world.regrid(id);
        }
        (world, ids)
    }

    #[test]
    fn an_untouched_loose_prop_falls_only_when_its_last_support_goes() {
        use super::super::tests::placement;
        use glam::Vec3;
        let mut items = [
            placement(81, Vec3::NEG_Z, 100.0, false, -1.0),
            placement(82, Vec3::Z, 100.0, false, -1.0),
            placement(83, Vec3::Y * 2.5, 50.0, false, 0.0),
        ];
        items[0].bounds = aabb([-2.0, -0.5, 0.0], [0.0, 0.5, 2.0]);
        items[1].bounds = aabb([0.0, -0.5, 0.0], [2.0, 0.5, 2.0]);
        items[2].bounds = aabb([-1.5, -0.5, 2.0], [1.5, 0.5, 3.0]);
        let mut world = PropWorld::default();
        world.add_tile(0, &mut items);
        let [a, b, top] = items.map(|p| p.prop_id);
        world.hide_model(a);
        assert!(world.live_lifetimes.is_empty());
        world.hide_model(b);
        assert_eq!(world.live_lifetimes, [top]);
        let ground = blackbox_vehicle::FlatGround::new(0.0);
        for _ in 0..30 {
            world.step(&ground, 1.0 / 60.0);
        }
        assert!(world.colliders[&top].body.as_ref().unwrap().rigid.position.y < 2.0);
        world.release_placement(top);
        assert!(world.hidden(top));
    }

    #[test]
    fn released_stack_waits_for_its_moved_base_then_returns_bottom_up() {
        let (mut world, [base, middle, top]) = stacked();
        for id in [top, middle] {
            world.release_placement(id);
            assert!(world.hidden(id));
            assert!(!world.colliders[&id].can_collide_with_objects());
        }
        world.release_placement(base);
        assert!(world.unsupported.is_empty());
        for id in [middle, top] {
            assert!(!world.scenery.models[&id].is_hidden());
            assert!(world.colliders[&id].can_collide_with_objects());
            assert_eq!(world.colliders[&id].body.as_ref().unwrap().displacement(), 0.0);
        }
    }

    #[test]
    fn a_collapsed_stack_stays_hidden_until_the_world_resets() {
        let (mut world, [base, middle, top]) = stacked();
        world.hide_model(base);
        world.release_placement(middle);
        world.release_placement(top);
        world.retry_unsupported();
        assert_eq!(world.unsupported.len(), 2);
        world.restore_all();
        assert!(world.unsupported.is_empty());
        assert!([base, middle, top].iter().all(|id| !world.scenery.models[id].is_hidden()));
    }

    #[test]
    fn a_nearby_lamp_does_not_replace_the_roof_beneath_a_sign() {
        use super::super::tests::placement;
        use glam::Vec3;
        for ids in [[84, 85], [85, 84]] {
            let mut props = [
                placement(ids[0], Vec3::Y, 100.0, false, -1.0),
                placement(ids[1], Vec3::Z, 100.0, false, -1.0),
                placement(86, Vec3::Y * 3.0, 50.0, false, 0.0),
            ];
            props[0].bounds = aabb([-1.0, -1.0, 0.0], [1.0, 1.0, 3.0]);
            props[1].bounds = aabb([0.6, -0.5, 0.0], [1.5, 0.5, 3.0]);
            props[2].bounds = aabb([-0.5, -0.5, 2.5], [0.5, 0.5, 3.5]);
            let mut world = PropWorld::default();
            world.add_tile(0, &mut props);
            let [roof, _, sign] = props.map(|p| p.prop_id);
            world.hide_model(roof);
            world.release_placement(sign);
            assert!(world.hidden(sign));
            assert_eq!(world.unsupported[&sign], [roof]);
        }
    }
}
