//! Resident scenery with persistent, fixed-step rigid bodies for original physics placements.

mod body;
mod contact;
mod effects;
mod fragments;
mod ground;
mod ids;
mod lifetime;
mod net;
mod obb;
mod original_camera;
mod pairs;
mod phases;
mod placed;
mod release;
mod restore;
pub(super) mod scenery;
mod sounds;
mod streaming;
#[cfg(test)]
mod tests;
mod traffic;
mod vehicle;
mod world_contacts;

use body::PropBody;
pub use contact::VehicleSweep;
pub use fragments::FragmentSpawn;
pub use net::MovingProp;
use obb::obb_overlap;
pub use obb::{Obb, PropOverlap};
pub use placed::PlacedSpawn;

use super::drive::walls::{ContactKind, ContactPoint, Impact};
use super::events::{DamageHit, OtherBody};
use super::object_geometry::{BodyGeometryFrame, primitive_at};
use super::{resident::Placed, space};
use crate::audio::{CarContact, ContactSource};
use blackbox_scene::Aabb;
use blackbox_vehicle::{
    Ground, Vehicle,
    rigid_body::{BodyState, GroundContact, Separation},
};
use glam::{Mat4, Vec3};
use nfsmw_data::world::{PropKind, PropShape};
use std::collections::HashMap;
use std::sync::Arc;

const CELL: f32 = 16.0;
type Cell = (i32, i32);
/// Id and cell maps. Every iteration over them is either order-independent or sorted before it affects results.
type FastMap<K, V> = HashMap<K, V, foldhash::fast::FixedState>;

struct Collider {
    collidable: bool,
    shape: Arc<PropShape>,
    transform: Mat4,
    inverse_transform: Mat4,
    original_bounds: Aabb,
    body: Option<PropBody>,
    cells: Vec<Cell>,
    effect_owner: u64,
    effect_lifetime: std::rc::Rc<()>,
}

impl Collider {
    /// Source object eligibility is independent of ground and world collision channels.
    fn can_collide_with_objects(&self) -> bool {
        self.collidable
            && self.body.as_ref().is_none_or(|body| {
                !body.lifetime.sinking
                    && body.rigid.state != BodyState::Frozen
                    && !body.geometry.primitives.is_empty()
                    && !self.shape.dynamics.as_ref().is_some_and(|spec| spec.no_object_collisions)
            })
    }

    /// Broad phase covers the collision geometry even when visual bounds are smaller.
    fn physics_bounds(&self) -> Aabb {
        let Some(body) = &self.body else {
            return self.shape.boxes.iter().fold(Aabb::EMPTY, |bounds, b| {
                let m = self.transform * Mat4::from_rotation_translation(b.rotation, b.centre);
                bounds.union(&Aabb::new(-b.half, b.half).transformed(&m))
            });
        };
        let mut bounds = Aabb::EMPTY;
        if self.shape.dynamics.as_ref().is_some_and(|spec| !spec.no_trigger) {
            contact::include_trigger(&mut bounds, body);
        }
        for primitive in &body.geometry.primitives {
            for b in [body.obb(primitive), primitive_at(primitive, body.previous)] {
                let m = Mat4::from_mat3_translation(b.axes, b.centre);
                let physics = Aabb::new(-b.half, b.half).transformed(&m);
                bounds.extend(space::to_render(physics.min.to_array()));
                bounds.extend(space::to_render(physics.max.to_array()));
            }
        }
        for point in body.geometry.ground_meshes.iter().flat_map(|m| &m.points) {
            bounds.extend(space::to_render((body.rigid.position + body.rigid.rotation() * point).to_array()));
        }
        bounds
    }

    fn pose(&self, alpha: f32) -> (Mat4, Aabb) {
        let Some(body) = &self.body else {
            return (self.transform, self.original_bounds);
        };
        let transform = body.transform(alpha);
        (transform, self.original_bounds.transformed(&(transform * self.inverse_transform)))
    }
}

/// Seconds a knocked-over prop stays gone (hidden) after the car hits it.
pub const REGENERATE_AFTER: f32 = 6.0;

#[derive(Default)]
pub struct PropWorld {
    colliders: FastMap<u32, Collider>,
    /// Seconds left before a knocked-over prop is drawn again.
    knocked: FastMap<u32, f32>,
    grid: FastMap<Cell, Vec<u32>>,
    tiles: HashMap<usize, Vec<u32>>,
    streaming: streaming::Streaming,
    /// Released placements waiting for at least one of their original supports.
    unsupported: std::collections::BTreeMap<u32, Vec<u32>>,
    next_id: u32,
    alpha: f32,
    fragments: std::collections::BTreeMap<u32, fragments::FragmentVisual>,
    scenery: scenery::SceneryEvents,
    /// Ids whose lifetime may be active, ascending and unique; `update_lifetimes` prunes the ones that are not.
    live_lifetimes: Vec<u32>,
    /// Per-tick scratch lists, kept across ticks so a steady world tick does not allocate.
    active_scratch: Vec<u32>,
    pair_scratch: Vec<pairs::OrderedPair>,
    span_scratch: Vec<(Vec3, f32)>,
    endpoint_scratch: Vec<(f32, usize)>,
    neighbour_scratch: Vec<u32>,
    sweep_x: bool,
    lifetime_scratch: Vec<u32>,
    candidate_scratch: Vec<u32>,
    contact_scratch: Vec<GroundContact>,
    barrier_scratch: Vec<blackbox_collision::WorldBarrier>,
    /// Prop-owned callbacks awaiting their completed fixed-tick audio record.
    sound_contacts: Vec<CarContact>,
    effect_contacts: Vec<super::impact_effects::Contact>,
}

/// The grid cells under `bounds`, x-major, without allocating.
fn cells(bounds: &Aabb) -> impl Iterator<Item = Cell> {
    let cell = |v: f32| (v / CELL).floor() as i32;
    let (x0, x1) = (cell(bounds.min.x), cell(bounds.max.x));
    let (y0, y1) = (cell(bounds.min.y), cell(bounds.max.y));
    (x0..=x1).flat_map(move |x| (y0..=y1).map(move |y| (x, y)))
}

impl PropWorld {
    pub fn add_tile(&mut self, tile: usize, placed: &mut [Placed]) {
        self.remove_tile(tile);
        let hidden = self.streaming.reload(tile);
        let mut ids = Vec::new();
        for (index, p) in placed.iter_mut().enumerate() {
            let Some(shape) = p.prop.clone() else { continue };
            self.next_id += 1;
            // Stable original IDs fix contact order in whatever order tiles complete. A prop with none is numbered by place.
            let own = ids::unspawned_id(tile, index, self.next_id);
            let mut id = p.spawner.map_or(own, |s| s.unique_id + 1);
            if self.colliders.contains_key(&id) {
                // Left without an id it would be drawn with no body: a car drives through it and a breaker never fires.
                log::warn!("prop {} of tile {tile} has the number {id} of a prop that stands already", shape.name);
                id = own;
            }
            let body = match (&p.spawner, &shape.bounds, &shape.dynamics) {
                (Some(spawn), Some(bounds), Some(spec)) => PropBody::new(spawn, bounds, spec, p.transform),
                _ => None,
            };
            if p.spawner.is_some() && body.is_none() {
                continue;
            }
            p.prop_id = id;
            if let (Some(bounds), Some(spec)) = (&shape.bounds, &shape.dynamics) {
                self.scenery.models.insert(id, scenery::SceneryModel::placed(p.parts.clone(), bounds.clone(), spec));
            }
            self.colliders.insert(
                id,
                Collider {
                    collidable: true,
                    shape,
                    transform: p.transform,
                    inverse_transform: p.transform.inverse(),
                    original_bounds: p.bounds,
                    body,
                    cells: Vec::new(),
                    effect_owner: super::impact_effects::next_owner(),
                    effect_lifetime: std::rc::Rc::new(()),
                },
            );
            if let Some(&fired) = hidden.get(&id) {
                self.restore_streamed_hidden(id, fired);
            }
            self.regrid(id);
            ids.push(id);
        }
        self.tiles.insert(tile, ids);
        self.retry_unsupported();
    }

    pub fn remove_tile(&mut self, tile: usize) {
        let Some(ids) = self.tiles.remove(&tile) else { return };
        self.remember_streamed(tile, &ids);
        for id in ids {
            self.unsupported.remove(&id);
            self.scenery.models.remove(&id);
            let Some(c) = self.colliders.remove(&id) else { continue };
            self.remove_cells(id, &c.cells);
        }
        self.remove_orphaned_fragments();
    }

    fn remove_cells(&mut self, id: u32, old: &[Cell]) {
        for cell in old {
            if let Some(ids) = self.grid.get_mut(cell) {
                ids.retain(|&n| n != id);
            }
            if self.grid.get(cell).is_some_and(Vec::is_empty) {
                self.grid.remove(cell);
            }
        }
    }

    fn regrid(&mut self, id: u32) {
        let Some(c) = self.colliders.get(&id) else { return };
        let bounds = match !c.can_collide_with_objects() {
            true => None,
            false => Some(c.physics_bounds()),
        };
        // An unchanged footprint is compared in place, so a body that stays in its cells does not allocate.
        let unchanged = match &bounds {
            Some(bounds) => cells(bounds).eq(c.cells.iter().copied()),
            None => c.cells.is_empty(),
        };
        if unchanged {
            return;
        }
        let new: Vec<Cell> = bounds.as_ref().map_or_else(Vec::new, |b| cells(b).collect());
        let Some(c) = self.colliders.get_mut(&id) else { return };
        let old = std::mem::replace(&mut c.cells, new);
        self.remove_cells(id, &old);
        for &cell in &self.colliders[&id].cells {
            self.grid.entry(cell).or_default().push(id);
        }
    }

    /// Fills `out` with the ids in the cells under `bounds`: ascending and unique, like the set it replaces.
    fn candidates(&self, bounds: &Aabb, out: &mut Vec<u32>) {
        out.clear();
        // A knocked-over prop is hidden, so nothing hits it until it is back.
        for cell in cells(bounds) {
            let Some(ids) = self.grid.get(&cell) else { continue };
            out.extend(ids.iter().copied().filter(|id| !self.hidden(*id)));
        }
        out.sort_unstable();
        out.dedup();
    }

    pub fn len(&self) -> usize {
        self.colliders.len()
    }
    /// Shared by the main view, shadows and the wet-road pass, which uses the original LOD.
    pub fn hidden(&self, id: u32) -> bool {
        self.knocked.contains_key(&id) || self.scenery.models.get(&id).is_some_and(|model| model.is_hidden())
    }

    pub fn knocked_count(&self) -> usize {
        self.colliders.values().filter(|c| c.body.as_ref().is_some_and(|b| b.moved)).count()
    }
    pub fn set_alpha(&mut self, alpha: f32) {
        self.alpha = alpha;
    }

    /// The scenery name of prop `id`, for the log.
    pub fn name(&self, id: u32) -> Option<&str> {
        self.colliders.get(&id).map(|c| c.shape.name.as_str())
    }

    /// Knock a prop over; it comes back after [`REGENERATE_AFTER`] seconds.
    pub fn knock(&mut self, id: u32) {
        self.knocked.insert(id, REGENERATE_AFTER);
    }

    /// Dynamic visual pose and bounds, interpolated on the same clock as cars.
    pub fn pose(&self, id: u32) -> Option<(Mat4, Aabb)> {
        Some(self.colliders.get(&id)?.pose(self.alpha))
    }

    pub fn near(&self, at: Vec3, radius: f32) -> Vec<(String, PropKind, Vec3, f32)> {
        let mut out: Vec<_> = self
            .colliders
            .values()
            .map(|c| {
                let p = c.pose(1.0).0.transform_point3(Vec3::ZERO);
                (c.shape.name.clone(), c.shape.kind, p, (p.x - at.x).hypot(p.y - at.y))
            })
            .filter(|r| r.3 <= radius)
            .collect();
        out.sort_by(|a, b| a.3.total_cmp(&b.3));
        out
    }

    /// Only scenery without a physics spawner participates in the legacy static-wall path.
    pub fn overlaps(&self, car: &Obb) -> Vec<PropOverlap> {
        let reach = car.half.length();
        let bounds = Aabb::new((car.centre - reach).to_array(), (car.centre + reach).to_array());
        // `&self` leaves no scratch to fill, so an id in several cells is tested once per cell and the
        // copies are dropped after sorting by id; each copy is identical, so the result is the same.
        let mut out: Vec<PropOverlap> = Vec::new();
        for cell in cells(&bounds) {
            let Some(ids) = self.grid.get(&cell) else { continue };
            for &id in ids {
                // A knocked-over prop is hidden, so nothing hits it until it is back.
                if self.hidden(id) {
                    continue;
                }
                out.extend(self.overlap(id, car));
            }
        }
        out.sort_unstable_by_key(|o| o.id);
        out.dedup_by_key(|o| o.id);
        out
    }

    /// The overlap of the car's box with scenery prop `id`, if it is static and the box really touches it.
    fn overlap(&self, id: u32, car: &Obb) -> Option<PropOverlap> {
        let c = self.colliders.get(&id)?;
        if c.body.is_some() {
            return None;
        }
        let deepest = c
            .shape
            .boxes
            .iter()
            .filter_map(|b| {
                let m = c.transform * Mat4::from_rotation_translation(b.rotation, b.centre);
                obb_overlap(car, &Obb::from_matrix(&m, b.half))
            })
            .max_by(|a, b| a.1.total_cmp(&b.1));
        let (normal, depth) = deepest?;
        Some(PropOverlap { id, kind: c.shape.kind, normal, depth })
    }
}
