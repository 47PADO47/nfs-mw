//! Coalesce reciprocal solver callbacks before spending any particle budget.
use super::{Kind, Patch, RANGE, RawContact, Surface, WallFx, handles, space};
use blackbox_attrib::{Database, vlt_hash};
use glam::Vec3;

pub(super) struct Pair {
    owner: u64,
    raw: RawContact,
    surface: Surface,
    prop: bool,
    camera: Vec3,
}

impl WallFx {
    pub(super) fn material(&mut self, db: &Database, key: u32) -> Surface {
        *self.surfaces.entry(key).or_insert_with(|| {
            let direct = Surface::of(key);
            if direct != Surface::Mixed {
                return direct;
            }
            db.collection_by_key(vlt_hash("simsurface"), key)
                .and_then(|c| c.lineage().take(12).map(|p| Surface::of(p.key())).find(|s| *s != Surface::Mixed))
                .unwrap_or(Surface::Mixed)
        })
    }

    pub(in crate::scenes::world::impact_effects) fn route(
        &mut self,
        db: &Database,
        owner: u64,
        raw: RawContact,
        camera: Vec3,
        prop: bool,
    ) {
        let raw = RawContact { point: raw.solver_point, ..raw };
        if !raw.point.is_finite()
            || !raw.delta_v.is_finite()
            || space::to_render(raw.point.to_array()).distance_squared(camera) > RANGE * RANGE
        {
            return;
        }
        let other = self.material(db, raw.surface);
        let own = self.material(db, raw.own_surface);
        let surface = match (own, other) {
            (Surface::Mixed, _) => other,
            (_, Surface::Glass | Surface::Plastic | Surface::Wood | Surface::Soft) => other,
            _ => own,
        };
        if raw.kind != Kind::Object {
            if prop
                || handles(raw)
                || (raw.kind == Kind::Ground
                    && raw.sliding.length_squared() > 100.0
                    && raw.delta_v > 0.08
                    && raw.bottom
                    && raw.normal.y > 0.72
                    && matches!(other, Surface::Metal | Surface::Masonry))
            {
                self.offer_material(owner, raw, camera, surface, Vec3::ZERO);
            }
            return;
        }
        // Both bodies report exactly the same world point and opposite normals. Prefer
        // the vehicle for orientation, but keep the impulse of a lightweight breakable.
        if let Some(pair) =
            self.pairs.iter_mut().find(|p| p.raw.point == raw.point && p.raw.normal.dot(raw.normal) < -0.99)
        {
            let delta = pair.raw.delta_v.max(raw.delta_v);
            let closing = pair.raw.closing.length().max(raw.closing.length());
            let sliding = if pair.raw.sliding == Vec3::ZERO { -raw.sliding } else { pair.raw.sliding };
            let material = match (pair.surface, surface) {
                (Surface::Glass | Surface::Plastic | Surface::Wood | Surface::Soft, _) => pair.surface,
                (_, Surface::Mixed) => pair.surface,
                _ => surface,
            };
            pair.raw.sliding = sliding;
            if pair.prop && !prop {
                pair.owner = owner;
                pair.raw = RawContact { sliding: -sliding, ..raw };
                pair.prop = false;
            }
            pair.surface = material;
            pair.raw.delta_v = delta;
            if pair.raw.closing == Vec3::ZERO {
                pair.raw.closing = -pair.raw.normal * closing;
            }

            return;
        }
        if self.pairs.len() < 64 {
            self.pairs.push(Pair { owner, raw, surface, prop, camera });
        }
    }

    pub(super) fn finish_pairs(&mut self) {
        let mut pairs = std::mem::take(&mut self.pairs);
        for Pair { owner, raw, surface, camera, .. } in pairs.drain(..) {
            let common = raw.owner_velocity - raw.sliding * 0.5;
            let drift = common - raw.normal * common.dot(raw.normal);
            self.offer_material(owner, raw, camera, surface, space::to_render(drift.to_array()).clamp_length_max(42.0));
        }
        self.pairs = pairs;
    }
}

impl Patch {
    /// Sweep only across a coherent patch, never between distant panels.
    pub(super) fn sweep(self, last: Option<Self>, dt: f32) -> Vec3 {
        let Some(old) = last else { return Vec3::ZERO };
        let delta = self.point - old.point;
        let limit = (dt * (self.tangent.length() + self.carry.length()) * 1.6 + 0.07).min(0.7);
        if self.surface != old.surface || self.normal.dot(old.normal) < 0.92 || delta.length_squared() > limit * limit {
            return Vec3::ZERO;
        }
        delta
    }
}
