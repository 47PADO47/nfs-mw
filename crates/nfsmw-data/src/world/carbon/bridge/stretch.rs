//! Keeping the rock whole where the ground is pressed down: the hill beside the road becomes a wall there, and a texture that
//! keeps its old places would be drawn out along it.

use blackbox_solid::{ShadingGroup, Solid};
use glam::{Vec2, Vec3};

/// A drop less than this shows nothing (metres).
const LEAST: f32 = 1.0;
/// Ground flatter than this does not tell which way its texture runs up the hill (the sine of its slope).
const SLOPE: f32 = 0.25;
/// The part of the texture's length that has to run one way for that way to count.
const AGREES: f32 = 0.3;

/// Moves the texture along with the corners of `solid` that went down by `drops`, as if the hill's side went on to there.
/// `before` are the places of its corners until then.
pub fn follow(solid: &mut Solid, before: &[Vec3], drops: &[f32]) {
    if !drops.iter().any(|drop| *drop > LEAST) {
        return;
    }
    let mut moved = vec![false; solid.vertices.len()];
    for at in 0..solid.groups.len() {
        let corners: Vec<[usize; 3]> = corners(solid, &solid.groups[at]).collect();
        let Some(up) = uphill(solid, before, &corners) else { continue };
        for i in corners.into_iter().flatten() {
            let Some(drop) = drops.get(i).filter(|drop| **drop > 0.0) else { continue };
            if std::mem::replace(&mut moved[i], true) {
                continue;
            }
            let uv = &mut solid.vertices[i].uv;
            *uv = (Vec2::from_array(*uv) - up * *drop).to_array();
        }
    }
}

fn corners(solid: &Solid, group: &ShadingGroup) -> impl Iterator<Item = [usize; 3]> {
    let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
    let base = group.base_vertex as usize;
    let all = solid.vertices.len();
    let triangles = solid.indices.get(range).unwrap_or(&[]).as_chunks::<3>().0;
    triangles.iter().map(move |t| t.map(|i| usize::from(i) + base)).filter(move |t| t.iter().all(|i| *i < all))
}

/// How the texture moves for a metre up the slopes of some triangles.
fn uphill(solid: &Solid, places: &[Vec3], triangles: &[[usize; 3]]) -> Option<Vec2> {
    let (mut sum, mut length, mut area) = (Vec2::ZERO, 0.0, 0.0);
    for triangle in triangles {
        let [a, b, c] = triangle.map(|i| places[i]);
        let [ta, tb, tc] = triangle.map(|i| Vec2::from_array(solid.vertices[i].uv));
        let (p, q) = (b - a, c - a);
        let across = p.cross(q);
        let size = across.length();
        let normal = across / size;
        let up = Vec3::Z - normal * normal.z;
        if size < 1e-4 || up.length() < SLOPE {
            continue;
        }
        let up = up.normalize();
        // `up` as parts of the two sides.
        let (s, t) = (up.cross(q).dot(across) / (size * size), p.cross(up).dot(across) / (size * size));
        let step = (tb - ta) * s + (tc - ta) * t;
        sum += step * size;
        length += step.length() * size;
        area += size;
    }
    (area > 0.0 && sum.length() > length * AGREES).then(|| sum.normalize() * (length / area))
}

#[cfg(test)]
mod tests {
    use super::super::mesh::Mesh;
    use super::*;

    #[test]
    fn the_texture_goes_down_with_the_ground() {
        // A slope of 45 degrees with a repeat every ten metres up it, whose foot goes down by five.
        let mut mesh = Mesh::new("SLOPE".into(), [0.0; 3]);
        let corners = [[0.0, 0.0, 0.0], [10.0, 0.0, 0.0], [0.0, 10.0, 10.0], [10.0, 10.0, 10.0]];
        let v = -200f32.sqrt() / 10.0;
        mesh.quad(corners, [[0.0, 0.0], [1.0, 0.0], [0.0, v], [1.0, v]], [128; 4]);
        mesh.material(3, ["ROCK"; 2]);
        let (mut solid, _) = mesh.finish();
        let places: Vec<_> = solid.vertices.iter().map(|v| Vec3::from_array(v.position)).collect();
        follow(&mut solid, &places, &[5.0, 5.0, 0.0, 0.0]);
        let uv = |i: usize| solid.vertices[i].uv;
        assert!((uv(0)[1] - 0.5).abs() < 1e-3 && (uv(1)[1] - 0.5).abs() < 1e-3 && uv(0)[0].abs() < 1e-3);
        assert_eq!(uv(2), [0.0, v]);
    }
}
