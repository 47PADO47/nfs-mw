//! The distinct placements of a ray scene: the main view's, the offscreen and the shadow instances merged by mesh,
//! transform and winding.
use std::cmp::Ordering;

use blackbox_gfx::Instance;

/// What tells two placements apart: mesh, transform (as bits) and winding.
pub(super) type Key = (usize, [u32; 16], bool);

/// One distinct placement: the first instance that asked for it, and the ray masks of all that did.
pub(super) struct Placement<'a> {
    pub instance: &'a Instance,
    pub mask: u8,
}

impl Placement<'_> {
    pub fn mesh(&self) -> usize {
        self.instance.mesh.raw()
    }

    pub fn key(&self) -> Key {
        (self.mesh(), bits(self.instance), self.instance.flip_winding)
    }
}

fn bits(instance: &Instance) -> [u32; 16] {
    instance.transform.to_cols_array().map(f32::to_bits)
}

/// The order of two instances' [`Key`]s. The transforms are only read when the meshes are the same.
fn order(a: &Instance, b: &Instance) -> Ordering {
    a.mesh
        .raw()
        .cmp(&b.mesh.raw())
        .then_with(|| bits(a).cmp(&bits(b)))
        .then_with(|| a.flip_winding.cmp(&b.flip_winding))
}

/// `instances` with their ray masks, one entry per distinct placement in [`Key`] order. The entry keeps the first
/// instance given and collects the masks of the others.
pub(super) fn merge<'a>(instances: impl Iterator<Item = (&'a Instance, u8)>) -> Vec<Placement<'a>> {
    let mut all: Vec<_> = instances.map(|(instance, mask)| Placement { instance, mask }).collect();
    // Stable: equal placements stay in the order given.
    all.sort_by(|a, b| order(a.instance, b.instance));
    all.dedup_by(|next, kept| {
        let same = order(next.instance, kept.instance).is_eq();
        if same {
            kept.mask |= next.mask;
        }
        same
    });
    all
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use blackbox_gfx::MeshHandle;
    use glam::{Mat4, Vec3};

    use super::*;

    fn instance(mesh: usize, x: f32, flip_winding: bool, emission: f32) -> Instance {
        let transform = Mat4::from_translation(Vec3::new(x, 0.0, 0.0));
        Instance { flip_winding, emission, ..Instance::new(MeshHandle::from_raw(mesh), transform) }
    }

    #[test]
    fn placements_match_an_ordered_map_that_keeps_the_first_instance() {
        // Few distinct values, so most placements repeat; negative x sorts by its bits, after the positive ones.
        let mut state = 7u32;
        let mut next = |n: u32| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (state >> 16) % n
        };
        let fed: Vec<(Instance, u8)> = (0..500)
            .map(|i| (instance(next(5) as usize, next(6) as f32 - 3.0, next(2) == 1, i as f32), 1 << next(2)))
            .collect();
        let mut expected: BTreeMap<Key, (f32, u8)> = BTreeMap::new();
        for (i, mask) in &fed {
            let key = (i.mesh.raw(), bits(i), i.flip_winding);
            expected.entry(key).or_insert((i.emission, 0)).1 |= mask;
        }
        let merged = merge(fed.iter().map(|(i, mask)| (i, *mask)));
        let got: Vec<_> = merged.iter().map(|p| (p.key(), (p.instance.emission, p.mask))).collect();
        assert!(got.len() < fed.len(), "the fixture repeats placements");
        assert_eq!(got, expected.into_iter().collect::<Vec<_>>());
    }
}
