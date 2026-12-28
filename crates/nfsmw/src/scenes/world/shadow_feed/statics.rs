//! The sun-shadow casters that only change when the resident scenery does.
use blackbox_gfx::{Instance, InstanceKey, MeshHandle};
use glam::Mat4;

use super::{admits_scenery, stable_lod};
use crate::scenes::world::props::PropWorld;
use crate::scenes::world::resident::Placed;
use crate::scenes::world::visibility::{self, NOT_A_PROP};
use crate::settings::WorldDetail;

/// The settings that decide which resident scenery casts.
#[derive(Clone, Copy, Default)]
pub(super) struct Eligibility {
    /// Fixed scenery smaller than this (metres) casts nothing; 0 lets every size cast.
    pub min_radius: f32,
    /// The world detail the player's view is drawn at: scenery it leaves out casts nothing.
    pub detail: WorldDetail,
}

impl Eligibility {
    /// Both settings as one number that changes when either does.
    pub fn bits(self) -> u64 {
        u64::from(self.min_radius.to_bits()) << 8 | self.detail as u64
    }
}

/// A placed prop: where it stands is the prop world's to say each frame (it can be knocked over, hidden or moving).
pub(super) struct PropCaster {
    id: u32,
    /// Where it was placed, for a prop the prop world has no pose for.
    transform: Mat4,
    mesh: Option<MeshHandle>,
    key: InstanceKey,
}

/// What the resident scenery contributes to the shadow casters.
#[derive(Default)]
pub(super) struct Statics {
    /// The leading instances of the caster list that never move, sorted by mesh.
    pub fixed_len: usize,
    /// Placed props, sorted by mesh so the instances they push come out nearly sorted.
    props: Vec<PropCaster>,
    swaying: Vec<Instance>,
}

impl Statics {
    /// Rebuilds from `placed`: the fixed casters replace `out`, sorted by mesh, and the props are listed for
    /// [`push_props`](Self::push_props).
    pub fn build<'a>(
        &mut self,
        placed: impl Iterator<Item = &'a Placed>,
        eligible: Eligibility,
        out: &mut Vec<Instance>,
    ) {
        out.clear();
        self.props.clear();
        self.swaying.clear();
        for p in placed {
            if !admits_scenery(p.radius, p.prop_id, eligible.min_radius) || !eligible.detail.admits(p.flags) {
                continue;
            }
            // Authored shadow overlays are receivers/art, not physical occluders.
            if !p.casts_sun_shadow || p.original_shadow {
                continue;
            }
            // Keep one available silhouette for the resident object's lifetime. Colour-view LOD
            // thresholds must not remove off-camera casters or substitute a foliage billboard.
            let lod = stable_lod(&p.lods);
            if p.prop_id != NOT_A_PROP {
                let mesh = lod.map(|(_, mesh)| mesh);
                self.props.push(PropCaster { id: p.prop_id, transform: p.transform, mesh, key: p.key });
                continue;
            }
            let Some((slot, mesh)) = lod else { continue };
            let instance = Instance::keyed(mesh, p.transform, p.key).with_flipped_winding(p.flip_winding());
            if p.sway_lods & (1 << slot) != 0 {
                self.swaying.push(instance);
                continue;
            }
            out.push(instance);
        }
        visibility::sort_by_mesh(out);
        self.fixed_len = out.len();
        self.props.sort_unstable_by_key(|c| c.mesh);
    }

    pub fn push_swaying(&self, frame: &blackbox_scenery::sway::SwayFrame, out: &mut Vec<Instance>) {
        out.extend(self.swaying.iter().map(|rest| {
            let mut instance = *rest;
            instance.transform = visibility::swayed(rest.transform, frame);
            instance
        }));
    }

    /// Appends the props that are standing now, where they are drawn this frame.
    pub fn push_props(&self, props: &PropWorld, out: &mut Vec<Instance>) {
        for c in &self.props {
            // A knocked-over prop is not drawn, so it casts nothing.
            if props.hidden(c.id) {
                continue;
            }
            let transform = props.pose(c.id).map_or(c.transform, |(pose, _)| pose);
            let first = out.len();
            if props.model_instances(c.id, transform, out) {
                for instance in &mut out[first..] {
                    instance.owner_key = c.key;
                }
                continue;
            }
            let Some(mesh) = c.mesh else { continue };
            out.push(Instance::keyed(mesh, transform, c.key));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_scene::Aabb;

    fn placed(mesh: Option<usize>, prop_id: u32, index: u32) -> Placed {
        Placed {
            lods: [mesh.map(MeshHandle::from_raw), None, None, None],
            detailed: None,
            transform: Mat4::from_translation(glam::Vec3::splat(index as f32)),
            bounds: Aabb::EMPTY,
            radius: 5.0,
            flags: 0,
            group: 0,
            prop: None,
            prop_id,
            key: InstanceKey::new(1, index),
            original_shadow: false,
            casts_sun_shadow: true,
            spawner: None,
            parts: None,
            signal: None,
            sway_lods: 0,
        }
    }

    #[test]
    fn scenery_is_sorted_and_props_are_listed_apart() {
        let mut overlay = placed(Some(9), 0, 3);
        overlay.original_shadow = true;
        let mut no_shadow = placed(Some(9), 0, 4);
        no_shadow.casts_sun_shadow = false;
        let list = [
            placed(Some(7), 0, 0),
            placed(Some(2), 0, 1),
            placed(Some(5), 12, 2),
            overlay,
            no_shadow,
            placed(None, 0, 5),
            placed(None, 13, 6),
        ];
        let (mut statics, mut out) = (Statics::default(), Vec::new());
        statics.build(list.iter(), Eligibility::default(), &mut out);
        let meshes: Vec<_> = out.iter().map(|i| i.mesh).collect();
        assert_eq!(meshes, [MeshHandle::from_raw(2), MeshHandle::from_raw(7)]);
        assert_eq!(statics.fixed_len, 2);
        assert_eq!(out[0].key, InstanceKey::new(1, 1));
        let ids: Vec<_> = statics.props.iter().map(|c| c.id).collect();
        assert_eq!(ids, [13, 12], "a prop without a mesh is still listed: its model may supply the meshes");
    }

    #[test]
    fn small_scenery_is_dropped_but_small_props_stay() {
        let mut small = placed(Some(1), 0, 0);
        small.radius = 0.1;
        let mut small_prop = placed(Some(1), 8, 1);
        small_prop.radius = 0.1;
        let list = [small, small_prop];
        let (mut statics, mut out) = (Statics::default(), Vec::new());
        statics.build(list.iter(), Eligibility { min_radius: 1.0, ..Default::default() }, &mut out);
        assert!(out.is_empty());
        assert_eq!(statics.props.len(), 1);
    }

    #[test]
    fn scenery_the_view_leaves_out_casts_nothing() {
        let mut low = placed(Some(1), 0, 0);
        low.flags = 0x40000;
        let mut high = placed(Some(2), 0, 1);
        high.flags = 0x80000;
        let list = [low, high];
        let casters = |detail| {
            let (mut statics, mut out) = (Statics::default(), Vec::new());
            statics.build(list.iter(), Eligibility { detail, ..Default::default() }, &mut out);
            out.iter().map(|i| i.key).collect::<Vec<_>>()
        };
        assert_eq!(casters(WorldDetail::Maximum), [InstanceKey::new(1, 1)]);
        assert_eq!(casters(WorldDetail::High), [InstanceKey::new(1, 0)]);
        let bits = |detail| Eligibility { min_radius: 0.5, detail }.bits();
        assert_ne!(bits(WorldDetail::Maximum), bits(WorldDetail::High), "a changed detail rebuilds the list");
    }

    #[test]
    fn a_rebuild_replaces_the_previous_list() {
        let list = [placed(Some(1), 0, 0)];
        let (mut statics, mut out) = (Statics::default(), Vec::new());
        statics.build(list.iter(), Eligibility::default(), &mut out);
        statics.build(list.iter(), Eligibility::default(), &mut out);
        assert_eq!(out.len(), 1);
    }
    #[test]
    fn swaying_scenery_follows_the_visible_pose_without_rebuilding_fixed_casters() {
        let fixed = placed(Some(1), 0, 0);
        let mut tree = placed(Some(2), 0, 1);
        tree.sway_lods = 1;
        let (mut statics, mut out) = (Statics::default(), Vec::new());
        statics.build([&fixed, &tree].into_iter(), Eligibility::default(), &mut out);
        assert_eq!(statics.fixed_len, 1);
        let a = blackbox_scenery::sway::SwayFrame {
            phase: 0.0,
            axis: [1.0, 0.0, 0.0],
            strength: 1.0,
            wind: [0.0; 2],
            blown: [0.0; 2],
        };
        let b = blackbox_scenery::sway::SwayFrame { phase: 90.0, ..a };
        statics.push_swaying(&a, &mut out);
        let first = out[1];
        out.truncate(statics.fixed_len);
        statics.push_swaying(&b, &mut out);
        assert_ne!(first.transform, out[1].transform);
        assert_eq!(out[1].transform, visibility::swayed(tree.transform, &b));
        assert_eq!(out[1].key, tree.key);
        assert_eq!(out[0].transform, fixed.transform);
    }
}
