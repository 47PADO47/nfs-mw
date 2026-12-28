//! The casters that move over a lamp's kept depth, and how much of the lamp's layer they make it draw again.
use super::cache::Drawn;
use super::restore::{Area, covered};
use crate::gpu::Renderer;
use blackbox_gfx::{Instance, InstanceKey};
use glam::{Mat3, Mat4, Vec3};
use std::collections::HashMap;

/// How far a caster may move before its shadow is drawn again, in texels of the map. Trees sway by millimetres a
/// frame where a texel covers centimetres.
const STEP: f32 = 0.25;

/// A moving caster as a layer shows it.
#[derive(Clone, Copy)]
pub(super) struct Mover {
    index: usize,
    key: InstanceKey,
    mesh: usize,
    /// Where it was drawn, and the texels it can cover there.
    transform: Mat4,
    area: Option<Area>,
}

/// The lamp and its map.
#[derive(Clone, Copy)]
pub(super) struct View {
    pub position: Vec3,
    pub matrix: Mat4,
    /// The angle of a texel in the middle of the map.
    pub texel: f32,
    pub resolution: u32,
}

/// What a frame draws of a layer.
pub(super) enum Plan {
    /// Nothing: it shows every caster where it is.
    Keep,
    /// These texels: the rest shows every caster where it is.
    Within(Area),
    Whole,
}

fn joined(a: Area, b: Area) -> Area {
    let (x, y) = (a[0].min(b[0]), a[1].min(b[1]));
    [x, y, (a[0] + a[2]).max(b[0] + b[2]) - x, (a[1] + a[3]).max(b[1] + b[3]) - y]
}

fn meet(a: Area, b: Area) -> bool {
    a[0] < b[0] + b[2] && b[0] < a[0] + a[2] && a[1] < b[1] + b[3] && b[1] < a[1] + a[3]
}

impl Renderer {
    /// The casters `moving` as the lamp's layer is to show them. Both lists are in caster order.
    pub(super) fn movers(
        &self,
        bounds: &[(usize, Vec3, f32)],
        moving: &[usize],
        casters: &[Instance],
        view: View,
    ) -> Vec<Mover> {
        let place = |&index: &usize| {
            let (_, center, radius) = bounds[bounds.binary_search_by_key(&index, |b| b.0).ok()?];
            let area = covered(view.matrix, view.resolution, (center, radius));
            let Instance { key, mesh, transform, .. } = casters[index];
            Some(Mover { index, key, mesh: mesh.raw(), transform, area })
        };
        moving.iter().filter_map(place).collect()
    }

    /// What to draw of a layer that shows `drawn`, so that it shows `movers`. Those it shows closely enough where they
    /// are now keep the place they were drawn at, so small moves add up; `moving` keeps the casters to draw.
    pub(super) fn plan(
        &self,
        drawn: Option<&Drawn>,
        movers: &mut [Mover],
        moving: &mut Vec<usize>,
        view: View,
    ) -> Plan {
        let Some(drawn) = drawn else { return Plan::Whole };
        let mut before: HashMap<_, _, foldhash::fast::FixedState> = HashMap::default();
        let mut stale: Option<Area> = None;
        let mut spoil = |area: Option<Area>| stale = stale.into_iter().chain(area).reduce(joined);
        for old in &drawn.movers {
            // An object drawn twice, or one without an identity, is drawn again.
            match old.key.is_transient() {
                true => spoil(old.area),
                false => before.insert(old.key, old).into_iter().for_each(|twin| spoil(twin.area)),
            }
        }
        for new in &mut *movers {
            let old = before.remove(&new.key);
            if let Some(old) = old.filter(|old| self.shows(old, new, view)) {
                new.transform = old.transform;
                new.area = old.area.into_iter().chain(new.area).reduce(joined);
                continue;
            }
            spoil(old.and_then(|old| old.area));
            spoil(new.area);
        }
        before.into_values().for_each(|gone| spoil(gone.area));
        let Some(area) = stale else { return Plan::Keep };
        if u64::from(area[2]) * u64::from(area[3]) > u64::from(view.resolution).pow(2) / 2 {
            return Plan::Whole;
        }
        moving.clear();
        moving.extend(movers.iter().filter(|m| m.area.is_some_and(|a| meet(a, area))).map(|m| m.index));
        Plan::Within(area)
    }

    /// Whether `new` would look the same drawn where `old` was, to a fraction of a texel.
    fn shows(&self, old: &Mover, new: &Mover, view: View) -> bool {
        if old.mesh != new.mesh {
            return false;
        }
        if old.transform == new.transform {
            return true;
        }
        let Some(mesh) = self.meshes.get(new.mesh) else { return false };
        let [x, y, z] = [new.transform.x_axis, new.transform.y_axis, new.transform.z_axis].map(|a| a.truncate());
        let scale = x.length().max(y.length()).max(z.length());
        let away = new.transform.transform_point3(mesh.center).distance(view.position) - mesh.radius * scale;
        moved(old.transform, new.transform, mesh.center, mesh.radius) < away * view.texel * STEP
    }
}

/// The furthest any point of a sphere moves from one transform to another, or a little more.
fn moved(from: Mat4, to: Mat4, center: Vec3, radius: f32) -> f32 {
    let turned = Mat3::from_mat4(to) - Mat3::from_mat4(from);
    let spread = turned.to_cols_array().iter().map(|v| v * v).sum::<f32>().sqrt();
    to.transform_point3(center).distance(from.transform_point3(center)) + radius * spread
}

#[cfg(test)]
mod tests {
    use super::moved;
    use glam::{Mat4, Vec3};

    #[test]
    fn no_point_of_a_sphere_moves_further_than_the_bound() {
        let from = Mat4::from_translation(Vec3::new(1000.0, 200.0, 5.0));
        let to = from * Mat4::from_rotation_y(0.02) * Mat4::from_translation(Vec3::X * 0.01);
        let (center, radius) = (Vec3::new(0.0, 0.0, 4.0), 5.0);
        let bound = moved(from, to, center, radius);
        for step in 0..1000 {
            let (turn, rise) = (step as f32 * 0.7, (step as f32 * 0.37).sin());
            let flat = (1.0 - rise * rise).sqrt();
            let point = center + Vec3::new(turn.cos() * flat, turn.sin() * flat, rise) * radius;
            assert!(to.transform_point3(point).distance(from.transform_point3(point)) <= bound + 1e-3);
        }
        assert!(bound < 0.3, "{bound}");
        assert_eq!(moved(from, from, center, radius), 0.0);
    }
}
