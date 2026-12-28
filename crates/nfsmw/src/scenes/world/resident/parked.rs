//! Seat parked props once, before creating their physics bodies. See docs/specs/parked-cars.md.
use super::{Placed, SectionResources};
use crate::modding::content::replace::ground::{Terrain, is_terrain, triangles_of};
use crate::scenes::world::space;
use blackbox_collision::CollisionWorld;
use blackbox_scene::Aabb;
use blackbox_solid::Solid;
use glam::{Mat4, Quat, Vec3};
use nfsmw_data::world::SectionData;

mod rows;

const RISE: f32 = 0.6;
const DROP: f32 = 1.8;
const TOLERANCE: f32 = 0.04;

fn parked_name(name: &str) -> bool {
    ["XO_MINIVAN_", "XO_CARBODYA_", "XO_CARBODYB_", "XO_CARSBLUE_", "XO_CARSGREEN_", "XO_CARSRED_", "XO_CARSSILVER_"]
        .iter()
        .any(|prefix| name.get(..prefix.len()).is_some_and(|p| p.eq_ignore_ascii_case(prefix)))
}

/// Measure once per mesh, including the active replacement. The highest detail
/// model supplies one pose for all levels so that switching detail cannot move it.
pub(super) fn wheels(solid: &Solid) -> Option<[Vec3; 4]> {
    if !parked_name(&solid.name) || solid.name.contains("_DEINST") {
        return None;
    }
    treads(|| solid.vertices.iter().map(|v| Vec3::from(v.position)))
}

/// The low patch in each outer quadrant excludes the floor pan and averages the tyre contact width.
fn treads<I: Iterator<Item = Vec3>>(points: impl Fn() -> I) -> Option<[Vec3; 4]> {
    let corner = |p: Vec3| usize::from(p.x < 0.0) * 2 + usize::from(p.y < 0.0);
    let outer = |p: &Vec3| p.x.abs() > 0.5 && p.y.abs() > 0.38;
    let mut low = [f32::INFINITY; 4];
    for p in points().filter(outer) {
        low[corner(p)] = low[corner(p)].min(p.z);
    }
    let mut patches = [Aabb::EMPTY; 4];
    for p in points().filter(outer) {
        let i = corner(p);
        if p.z <= low[i] + 0.026 {
            patches[i].extend(p);
        }
    }
    if patches.iter().any(Aabb::is_empty) {
        return None;
    }
    Some(std::array::from_fn(|i| patches[i].center().with_z(low[i])))
}

pub(in crate::scenes::world) struct Parking {
    surface: Option<Terrain>,
}

/// Restrict the surface search to nearby road/terrain and garage decks. Some lots
/// have no physical ground. Shadow cards and panorama meshes are never supports.
pub(super) fn prepare(data: &mut SectionData) -> Option<Parking> {
    if !data.scenery.iter().any(|s| s.infos.iter().any(|info| parked_name(&info.name))) {
        return None;
    }
    let mut triangles = Vec::new();
    for solid in &data.solids {
        if is_terrain(&solid.name) {
            triangles_of(solid, &mut triangles);
        }
        if solid.name.eq_ignore_ascii_case("XB_TC_PARKING_1B_00") {
            for section in &data.scenery {
                for inst in &section.instances {
                    if !section.info_of(inst).is_some_and(|info| info.solid_keys.contains(&solid.name_hash)) {
                        continue;
                    }
                    let start = triangles.len();
                    triangles_of(solid, &mut triangles);
                    let frame = Mat4::from_cols_array_2d(&inst.matrix_columns());
                    for p in triangles[start..].iter_mut().flatten() {
                        *p = frame.transform_point3(Vec3::from(*p)).to_array();
                    }
                }
            }
        }
    }
    triangles.retain(|t| {
        let [a, b, c] = t.map(Vec3::from);
        let normal = (b - a).cross(c - a);
        normal.z.abs() > 0.87 * normal.length()
    });
    let surface = Terrain::from_triangles(triangles);
    if let Some(ground) = &surface {
        rows::seat(data, ground);
    }
    Some(Parking { surface })
}

fn pavement(ground: &Terrain, point: Vec3) -> Option<f32> {
    ground.surface(point.truncate().to_array(), point.z, DROP, RISE)
}

impl Parking {
    pub(in crate::scenes::world) fn seat(
        &self,
        placed: &mut [Placed],
        own: &mut SectionResources,
        shared: &SectionResources,
        collision: &CollisionWorld,
    ) {
        for car in placed.iter_mut() {
            let Some(mesh) = car.lods[0] else { continue };
            let Some(wheels) = own.parked_wheels.get(&mesh).or_else(|| shared.parked_wheels.get(&mesh)) else {
                continue;
            };
            let points = wheels.map(|p| car.transform.transform_point3(p));
            let hit = |p: Vec3| {
                self.surface
                    .as_ref()
                    .and_then(|g| pavement(g, p))
                    .or_else(|| space::ground_below(collision, p.x, p.y, p.z + RISE, p.z - DROP))
            };
            let Some(change) = fit(points, car.transform.w_axis.truncate(), hit) else { continue };
            change.apply(car);
        }
        for reflection in &mut own.reflection_placed {
            let Some(car) = reflection.player_index.and_then(|i| placed.get(i)) else { continue };
            if reflection.lods == car.lods
                && car.lods[0]
                    .is_some_and(|m| own.parked_wheels.contains_key(&m) || shared.parked_wheels.contains_key(&m))
            {
                reflection.transform = car.transform;
                reflection.bounds = car.bounds;
            }
        }
    }
}

struct Change {
    rotation: Quat,
    matrix: Mat4,
}

impl Change {
    fn apply(&self, car: &mut Placed) {
        car.transform = self.matrix * car.transform;
        car.bounds = car.bounds.transformed(&self.matrix);
        if let Some(spawn) = &mut car.spawner {
            let p = self.matrix.transform_point3(space::to_render(spawn.position));
            spawn.position = space::to_physics(p);
            // The render-to-physics permutation reverses handedness, so negate the rotation axis.
            let axis = -Vec3::from(space::to_physics(self.rotation.xyz()));
            let rotation = Quat::from_xyzw(axis.x, axis.y, axis.z, self.rotation.w);
            spawn.orientation = (rotation * Quat::from_array(spawn.orientation)).to_array();
        }
    }
}

/// Fit one plane through opposing axle and side averages. Reject steps, missing
/// supports and jumps between floors instead of bending the body to fit them.
fn fit(points: [Vec3; 4], pivot: Vec3, height: impl Fn(Vec3) -> Option<f32>) -> Option<Change> {
    let mut ground = points;
    let mut worst = 0.0_f32;
    for p in &mut ground {
        let z = height(*p)?;
        let dz = z - p.z;
        if !(-DROP..=RISE).contains(&dz) {
            return None;
        }
        worst = worst.max(dz.abs());
        p.z = z;
    }
    if worst < TOLERANCE {
        return None;
    }
    let normal = |[fl, fr, rl, rr]: [Vec3; 4]| {
        let fore = (fl - rl) + (fr - rr);
        let left = (fl - fr) + (rl - rr);
        fore.cross(left).try_normalize()
    };
    let from = normal(points)?;
    let to = normal(ground)?;
    if to.z.abs() < 0.87 || from.dot(to) < 0.98 {
        return None;
    }
    let rotation = Quat::from_rotation_arc(from, to);
    let residual: [f32; 4] = std::array::from_fn(|i| {
        let p = pivot + rotation * (points[i] - pivot);
        ground[i].z - p.z
    });
    let lift = residual.iter().sum::<f32>() * 0.25;
    if residual.iter().any(|&r| (r - lift).abs() > TOLERANCE) {
        return None;
    }
    let matrix = Mat4::from_rotation_translation(rotation, pivot + Vec3::Z * lift - rotation * pivot);
    Some(Change { rotation, matrix })
}

#[cfg(test)]
mod tests;
