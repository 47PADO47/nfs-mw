//! Decorative parking rows have one world-space mesh for several cars.
//! Partition along empty bands and verify no triangle crosses a proposed cut.
use super::{Aabb, Solid, Terrain, fit, parked_name, pavement, treads};
use glam::{Mat4, Quat, Vec3};
use nfsmw_data::world::SectionData;

pub(super) fn seat(data: &mut SectionData, ground: &Terrain) {
    for solid in &mut data.solids {
        if !parked_name(&solid.name) || !solid.name.contains("_DEINST") {
            continue;
        }
        let Some(bounds) = adjust(solid, ground) else { continue };
        for section in &mut data.scenery {
            for inst in &mut section.instances {
                let Some(info) = section.infos.get(inst.info_index as usize) else { continue };
                if info.solid_keys.contains(&solid.name_hash) {
                    let frame = Mat4::from_cols_array_2d(&inst.matrix_columns());
                    let moved = bounds.transformed(&frame);
                    inst.bbox_min = moved.min.to_array();
                    inst.bbox_max = moved.max.to_array();
                }
            }
        }
    }
}

fn adjust(solid: &mut Solid, ground: &Terrain) -> Option<Aabb> {
    let points: Vec<_> = solid.vertices.iter().map(|v| Vec3::from(v.position)).collect();
    let mut labels = vec![0; points.len()];
    let mut changes = vec![None];
    let mut pending = vec![(0..points.len()).collect::<Vec<_>>()];
    while let Some(mut indices) = pending.pop() {
        let span = |angle: f32| {
            let mut bounds = Aabb::EMPTY;
            let turn = Quat::from_rotation_z(angle);
            for &i in &indices {
                bounds.extend(turn * points[i]);
            }
            (turn, bounds)
        };
        let (turn, bounds) = (0..18)
            .map(|i| span(i as f32 * std::f32::consts::FRAC_PI_2 / 18.0))
            .min_by(|(_, a), (_, b)| area(a).total_cmp(&area(b)))?;
        let size = bounds.max - bounds.min;
        if size.max_element() > 5.6 || size.x.min(size.y) > 2.5 || size.z > 2.5 {
            if let Some(at) = split(&points, &mut indices) {
                pending.push(indices.split_off(at));
                pending.push(indices);
            }
            continue;
        }
        let length = size.x.max(size.y);
        if length < 3.4 || size.x.min(size.y) < 1.4 || size.z < 0.8 {
            continue;
        }
        let centre = turn.inverse() * bounds.center();
        let local = match size.x >= size.y {
            true => turn,
            false => Quat::from_rotation_z(std::f32::consts::FRAC_PI_2) * turn,
        };
        let Some(wheels) = treads(|| indices.iter().map(|&i| local * (points[i] - centre))) else { continue };
        let wheels = wheels.map(|v| centre + local.inverse() * v);
        let Some(change) = fit(wheels, centre, |p| pavement(ground, p)) else { continue };
        for i in indices {
            labels[i] = changes.len();
        }
        changes.push(Some(change));
    }
    if changes.len() == 1 {
        return None;
    }
    for group in &solid.groups {
        let first = group.first_index as usize;
        let indices = solid.indices.get(first..first + group.num_indices as usize)?;
        for &[a, b, c] in indices.as_chunks::<3>().0 {
            let label = |i: u16| labels.get(group.base_vertex as usize + usize::from(i));
            if label(a)? != label(b)? || label(a)? != label(c)? {
                return None;
            }
        }
    }
    let mut bounds = Aabb::EMPTY;
    for (i, v) in solid.vertices.iter_mut().enumerate() {
        if let Some(change) = &changes[labels[i]] {
            v.position = change.matrix.transform_point3(points[i]).to_array();
            v.normal = (change.rotation * Vec3::from(v.normal)).to_array();
            if let Some(tangent) = solid.tangents.as_mut().and_then(|v| v.get_mut(i)) {
                let [x, y, z, sign] = *tangent;
                *tangent = (change.rotation * Vec3::new(x, y, z)).extend(sign).to_array();
            }
        }
        bounds.extend(v.position.into());
    }
    for group in &mut solid.groups {
        let start = group.first_index as usize;
        let mut part = Aabb::EMPTY;
        for &index in &solid.indices[start..start + group.num_indices as usize] {
            part.extend(solid.vertices[group.base_vertex as usize + usize::from(index)].position.into());
        }
        if !part.is_empty() {
            group.bounds_min = part.min.to_array();
            group.bounds_max = part.max.to_array();
        }
    }
    solid.bounds_min = bounds.min.to_array();
    solid.bounds_max = bounds.max.to_array();
    Some(bounds)
}

fn area(a: &Aabb) -> f32 {
    let size = a.max - a.min;
    size.x * size.y
}

/// Split along the widest clear band, which may be oblique to the street or between
/// two floors. The occupancy bins keep the search linear in the number of vertices.
fn split(points: &[Vec3], indices: &mut [usize]) -> Option<usize> {
    const BIN: f32 = 0.1;
    let mut best = 2;
    let mut cut = None;
    let axes = (0..12).map(|i| {
        let (sin, cos) = (i as f32 * std::f32::consts::PI / 12.0).sin_cos();
        Vec3::new(cos, sin, 0.0)
    });
    let mut bins = Vec::new();
    for axis in std::iter::once(Vec3::Z).chain(axes) {
        let low = indices.iter().map(|&i| axis.dot(points[i])).fold(f32::INFINITY, f32::min);
        bins.clear();
        let mut valid = true;
        for &i in indices.iter() {
            let bin = ((axis.dot(points[i]) - low) / BIN) as usize;
            if bin >= 8192 {
                valid = false;
                break;
            }
            if bin >= bins.len() {
                bins.resize(bin + 1, false);
            }
            bins[bin] = true;
        }
        if !valid {
            continue;
        }
        let mut last = 0;
        for (i, &occupied) in bins.iter().enumerate() {
            if !occupied {
                continue;
            }
            let gap = i - last;
            if gap > best {
                best = gap;
                cut = Some((axis, low + (i + last) as f32 * 0.5 * BIN));
            }
            last = i;
        }
    }
    let (axis, limit) = cut?;
    let mut left = 0;
    for right in 0..indices.len() {
        if points[indices[right]].dot(axis) < limit {
            indices.swap(left, right);
            left += 1;
        }
    }
    (left > 0 && left < indices.len()).then_some(left)
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_solid::{GroupSource, SolidSource, Vertex, read_solids, write_geometry_pack};

    fn pair() -> Solid {
        let mut vertices = Vec::new();
        let mut indices = Vec::new();
        for (y, z) in [(0.0, -0.3), (8.0, 1.3)] {
            let start = vertices.len() as u16;
            for x in [-2.0, 2.0] {
                for side in [-0.8, 0.8] {
                    for up in [0.0, 1.2] {
                        vertices.push(Vertex {
                            position: [x, y + side, z + up],
                            normal: [0.0, 0.0, 1.0],
                            color_bgra: [128; 4],
                            uv: [0.0; 2],
                        });
                    }
                }
            }
            indices.extend([0, 2, 4, 2, 4, 6, 1, 3, 5, 3, 5, 7].map(|i| i + start));
        }
        let mut source = SolidSource::new("row", vec![GroupSource::new(vertices, indices)]);
        source.texture_hashes.push(1);
        read_solids(&write_geometry_pack(&[source]).unwrap()).unwrap().pop().unwrap()
    }

    fn flat() -> Terrain {
        Terrain::from_triangles(vec![[[-20.0, -20.0, 0.0], [20.0, -20.0, 0.0], [0.0, 25.0, 0.0]]]).unwrap()
    }

    #[test]
    fn one_mesh_can_contain_both_sunken_and_floating_cars() {
        let mut row = pair();
        let bounds = adjust(&mut row, &flat()).unwrap();
        assert!(bounds.min.z.abs() < 0.001);
        assert!((bounds.max.z - 1.2).abs() < 0.001);
        assert!(adjust(&mut row, &flat()).is_none(), "already seated");
    }

    #[test]
    fn never_split_a_triangle_between_two_cars() {
        let mut row = pair();
        row.indices[0] = 12;
        let before = row.clone();
        assert!(adjust(&mut row, &flat()).is_none());
        assert_eq!(row, before);
    }
}
