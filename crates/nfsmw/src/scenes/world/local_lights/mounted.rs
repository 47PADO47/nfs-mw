//! Lamps that hang on a wall or under a ceiling, and models that hold many lamps in one mesh.
use super::Fixture;
use super::city::{self, Style};
use super::fixtures::group_indices;
use blackbox_hash::bstring_hash;
use blackbox_solid::{ShadingGroup, Solid};
use glam::{Vec2, Vec3};
use std::collections::BTreeMap;
use std::sync::Arc;

/// Triangles closer together than this belong to the same lamp, metres.
const GAP: f32 = 0.25;
/// A wall lamp shines down and away from its wall in equal parts, from this far in front of its glass.
const IN_FRONT: f32 = 0.15;
/// Glass with less than this part of its area on one side shines all around.
const ONE_SIDED: f32 = 0.2;
/// The lamps of the tunnels under Rockport's refinery are painted on a strip in their roof, with a light every few metres.
const STRIP: (&str, &str) = ("TRN_CP_OILREF", "ARC_TUNYELLOWLIGHTS");
const APART: f32 = 12.0;

/// A triangle of lamp glass and the way its corners face.
#[derive(Clone, Copy)]
pub(super) struct Facet {
    pub p: [Vec3; 3],
    normal: Vec3,
}

/// The way glass faces; nothing for a lantern, which has glass all around.
fn facing(glass: &[Facet]) -> Vec3 {
    let sum: Vec3 = glass.iter().map(|f| f.normal).sum();
    match sum.length() > ONE_SIDED * glass.iter().map(|f| f.normal.length()).sum::<f32>() {
        true => sum.normalize_or_zero(),
        false => Vec3::ZERO,
    }
}

/// The triangles of `group`; empty when they do not all lie in the model.
pub(super) fn facets(solid: &Solid, group: &ShadingGroup) -> Vec<Facet> {
    let Some(indices) = group_indices(solid, group) else { return Vec::new() };
    let base = group.base_vertex as usize;
    let facet = |triangle: &[u16; 3]| {
        let [a, b, c] = triangle.map(|i| solid.vertices.get(base + usize::from(i)));
        let corners = [a?, b?, c?];
        let p = corners.map(|v| Vec3::from_array(v.position));
        let facing: Vec3 = corners.iter().map(|v| Vec3::from_array(v.normal)).sum();
        let area = (p[1] - p[0]).cross(p[2] - p[0]).length() * 0.5;
        Some(Facet { p, normal: facing.normalize_or_zero() * area })
    };
    let (triangles, _) = indices.as_chunks::<3>();
    triangles.iter().map(facet).collect::<Option<_>>().unwrap_or_default()
}

fn bounds(facets: &[Facet]) -> (Vec3, Vec3) {
    let corners = || facets.iter().flat_map(|f| f.p);
    (corners().fold(Vec3::INFINITY, Vec3::min), corners().fold(Vec3::NEG_INFINITY, Vec3::max))
}

pub(super) fn points(facets: &[Facet]) -> Vec<Vec3> {
    facets.iter().flat_map(|f| f.p).collect()
}

/// Splits a mesh into the lamps in it: triangles that touch, or nearly.
pub(super) fn pieces(facets: Vec<Facet>) -> Vec<Vec<Facet>> {
    let mut pieces: Vec<(Vec3, Vec3, Vec<Facet>)> = Vec::new();
    for facet in facets {
        let (mut low, mut high) = bounds(&[facet]);
        let mut piece = vec![facet];
        // The triangle joins every piece it touches into one.
        pieces.retain_mut(|(l, h, own)| {
            let apart = (low - *h).max(*l - high).max_element() > GAP;
            if !apart {
                (low, high) = (low.min(*l), high.max(*h));
                piece.append(own);
            }
            apart
        });
        pieces.push((low, high, piece));
    }
    pieces.into_iter().map(|(_, _, piece)| piece).collect()
}

/// A lamp of a tunnel, which shines the way its glass faces.
pub(super) fn tube(glass: &[Facet]) -> Option<Fixture> {
    spot(Style::Tube, glass)
}

/// A small lamp aimed at a wall or up from the ground.
pub(super) fn aimed(glass: &[Facet]) -> Option<Fixture> {
    spot(Style::Shelter, glass)
}

fn spot(style: Style, glass: &[Facet]) -> Option<Fixture> {
    let direction = facing(glass).try_normalize()?;
    let (low, high) = bounds(glass);
    let middle = (low + high) * 0.5;
    let depth = (high - low).dot(direction.abs()) * 0.5;
    Some(Fixture {
        style,
        position: middle + direction * (depth + 0.08),
        direction,
        street: style != Style::Tube,
        fixed: true,
        lens: Some(Arc::from(points(glass))),
        lens_half: ((high - low).truncate() * 0.5).clamp(Vec2::splat(0.08), Vec2::splat(0.7)),
        glow_position: middle,
        lantern_half_height: 0.0,
        glass: false,
    })
}

/// A lamp on a wall, which lights the wall under it and the ground before it.
pub(super) fn wall(glass: &[Facet]) -> Option<Fixture> {
    let out = facing(glass).with_z(0.0).normalize_or_zero();
    let mut lamp = city::source(Style::Wall, points(glass))?;
    let (low, high) = bounds(glass);
    lamp.position = lamp.glow_position + out * ((high - low).dot(out.abs()) * 0.5 + IN_FRONT);
    lamp.direction = (out - Vec3::Z).normalize();
    lamp.fixed = true;
    Some(lamp)
}

/// The lights of a strip of painted lamps in a tunnel's roof, `None` for any other model.
pub(super) fn strips(name: &str, solid: &Solid) -> Option<Vec<Fixture>> {
    let texture = name.starts_with(STRIP.0).then(|| bstring_hash(STRIP.1))?;
    let mut stretches: BTreeMap<[i32; 2], Vec<Facet>> = BTreeMap::new();
    for group in solid.groups.iter().filter(|g| g.diffuse_texture(solid) == Some(texture)) {
        for facet in facets(solid, group) {
            let middle = (facet.p[0] + facet.p[1] + facet.p[2]) / 3.0;
            let cell = (middle.truncate() / APART).floor();
            stretches.entry([cell.x as i32, cell.y as i32]).or_default().push(facet);
        }
    }
    // The strip is painted as lit; a lens over it would hide the paint.
    Some(stretches.values().filter_map(|strip| Some(Fixture { lens: None, ..tube(strip)? })).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(at: Vec3, normal: Vec3) -> Facet {
        Facet { p: [at, at + Vec3::X * 0.3, at + Vec3::Z * 0.3], normal }
    }

    #[test]
    fn a_mesh_of_many_lamps_falls_apart_into_them() {
        let lamps = [Vec3::ZERO, Vec3::X * 9.0, Vec3::Y * 20.0];
        let mesh: Vec<_> = lamps.iter().flat_map(|&at| [pane(at, Vec3::NEG_Y), pane(at + 0.1, Vec3::NEG_Y)]).collect();
        let pieces = pieces(mesh);
        assert_eq!(pieces.len(), 3);
        for (piece, lamp) in pieces.iter().zip(lamps) {
            let light = wall(piece).unwrap();
            assert!(light.position.distance(lamp) < 0.8, "{:?}", light.position);
            assert!(light.direction.y < -0.5 && light.direction.z < -0.5);
        }
    }

    #[test]
    fn a_triangle_between_two_pieces_joins_them() {
        let row = [0.0, 1.0, 0.5].map(|x| pane(Vec3::X * x, Vec3::NEG_Y));
        assert_eq!(pieces(row.to_vec()).len(), 1);
    }

    #[test]
    fn a_tunnel_lamp_shines_the_way_its_glass_faces_and_never_counts_as_knocked_over() {
        let light = tube(&[pane(Vec3::ZERO, Vec3::NEG_Y)]).unwrap();
        assert_eq!(light.direction, Vec3::NEG_Y);
        assert!(light.position.y < 0.0 && !light.street && light.fixed);
    }
}
