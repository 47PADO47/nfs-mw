//! What of Carbon's distant hills stands where the joined world has something else. The canyon's go round the whole canyon at
//! up to 8 km, so their western part would stand in the sea between the canyon and Palmont, and in Palmont itself; Palmont's
//! eastern ones stand across the bridge.

use blackbox_solid::Solid;

use super::part::Part;

/// How the names of the canyon's begin. West of the shore the canyon road comes down to they sink slowly into the sea, and
/// what lies west of the second line goes.
const CANYON_HILLS: &str = "PAN_CTDRIFTE_TRN";
const SHORE: f32 = -1900.0;
const WEST: f32 = -2750.0;
/// The bridge crosses there: this far beside it (y, and how far to each side) they end at the shore, and from so much farther
/// out they have the whole way down.
const BRIDGE: [f32; 2] = [1300.0, 500.0];
const BESIDE: f32 = 600.0;
const AT_ONCE: f32 = 60.0;
/// How far past [`WEST`] a hill that goes on there comes, and how deep they all end.
const RUN_OUT: f32 = 260.0;
const UNDER: f32 = -30.0;
/// Palmont's, and the place (low and high corner) of the two ridges between it and the canyon.
const CITY_HILLS: &str = "PAN_MNTS_EAST";
const BETWEEN: [[f32; 2]; 2] = [[-2700.0, -1225.0], [-1500.0, 4000.0]];

/// The hills that go on past that place sink into the sea over so many metres towards it.
const SINKS: f32 = 1100.0;

/// Takes those hills out of a model of `part`. Another section than the one with the model may place it, so the names tell.
pub fn cut(solid: &mut Solid, part: Part) {
    match part {
        Part::Canyon if solid.name.starts_with(CANYON_HILLS) => {
            sink(solid, part, west_of_the_shore);
            remove(solid, part, |corners| corners.iter().all(|p| p[0] < WEST));
            run_out(solid, part);
        }
        Part::City if solid.name.starts_with(CITY_HILLS) => {
            let within = |p: &[f32; 2]| (0..2).all(|axis| (BETWEEN[0][axis]..=BETWEEN[1][axis]).contains(&p[axis]));
            sink(solid, part, towards_the_canyon);
            remove(solid, part, |corners| corners.iter().all(within));
        }
        _ => {}
    }
}

/// Lets the hills of a model down into the sea by the part of the way (0 to 1) that `part_at` gives each place (x, y).
fn sink(solid: &mut Solid, part: Part, part_at: fn([f32; 2]) -> f32) {
    let by = part.offset();
    let origin: [f32; 3] = std::array::from_fn(|axis| solid.transform[12 + axis] + by[axis]);
    for [x, y, z] in solid.vertices.iter_mut().map(|v| &mut v.position) {
        let height = *z + origin[2];
        *z = sunk(height, part_at([*x + origin[0], *y + origin[1]])) - origin[2];
    }
}

fn sunk(height: f32, part: f32) -> f32 {
    let t = part.clamp(0.0, 1.0);
    height + (UNDER.min(height) - height) * t * t * (3.0 - 2.0 * t)
}

/// How far down the canyon's hills are at a place: not at all before the shore, all the way at [`WEST`].
fn west_of_the_shore([x, y]: [f32; 2]) -> f32 {
    let aside = (((y - BRIDGE[0]).abs() - BRIDGE[1]) / BESIDE).clamp(0.0, 1.0);
    let way = AT_ONCE + (SHORE - WEST - AT_ONCE) * aside;
    (SHORE - x) / way
}

/// How far down Palmont's are: all the way where [`BETWEEN`] begins.
fn towards_the_canyon(p: [f32; 2]) -> f32 {
    let out = [0, 1].map(|axis| (BETWEEN[0][axis] - p[axis]).max(p[axis] - BETWEEN[1][axis]).max(0.0));
    1.0 - out[0].hypot(out[1]) / SINKS
}

/// Bends what is left of a hill west of [`WEST`] down into the sea: each corner there goes back towards the neighbour that
/// stands east of it.
fn run_out(solid: &mut Solid, part: Part) {
    let by = part.offset();
    let west = WEST - by[0] - solid.transform[12];
    let under = UNDER - by[2] - solid.transform[14];
    let mut bent = std::collections::HashMap::new();
    for group in &solid.groups {
        let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
        for triangle in solid.indices.get(range).unwrap_or_default().as_chunks::<3>().0 {
            let corners = triangle.map(|i| usize::from(i) + group.base_vertex as usize);
            let place = |i: usize| solid.vertices.get(i).map(|v| (v.position, v.uv));
            let Some(east) = corners.iter().filter_map(|i| place(*i)).max_by(|a, b| a.0[0].total_cmp(&b.0[0])) else {
                continue;
            };
            for i in corners.into_iter().filter(|_| east.0[0] >= west) {
                let Some((from, uv)) = place(i).filter(|(p, _)| p[0] < west) else { continue };
                let part = ((east.0[0] - west + RUN_OUT) / (east.0[0] - from[0])).min(1.0);
                let toward = |a: f32, b: f32| a + (b - a) * part;
                let position = [toward(east.0[0], from[0]), toward(east.0[1], from[1]), under.min(from[2])];
                bent.entry(i).or_insert((position, [toward(east.1[0], uv[0]), toward(east.1[1], uv[1])]));
            }
        }
    }
    for (i, (position, uv)) in bent {
        solid.vertices[i].position = position;
        solid.vertices[i].uv = uv;
    }
}

/// Removes the triangles whose corners, in the joined world's (x, y), are `unwanted`. Such a model stands at its pivot in
/// Carbon's own map.
fn remove(solid: &mut Solid, part: Part, unwanted: impl Fn([[f32; 2]; 3]) -> bool) {
    let by = part.offset();
    let origin = [solid.transform[12] + by[0], solid.transform[13] + by[1]];
    for group in &solid.groups {
        let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
        let Some(indices) = solid.indices.get_mut(range) else { continue };
        for triangle in indices.as_chunks_mut::<3>().0 {
            let corners = triangle.map(|i| {
                let vertex = solid.vertices.get(usize::from(i) + group.base_vertex as usize);
                vertex.map_or([f32::NAN; 2], |v| [v.position[0] + origin[0], v.position[1] + origin[1]])
            });
            if unwanted(corners) {
                *triangle = [triangle[0]; 3];
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_hill_sinks_slowly_west_of_the_shore() {
        let height = |x: f32, height: f32| sunk(height, west_of_the_shore([x, 3000.0]));
        assert_eq!(height(SHORE + 10.0, 400.0), 400.0);
        assert_eq!(height(WEST - 10.0, 400.0), UNDER);
        assert_eq!(height(WEST - 10.0, -80.0), -80.0, "what is deeper stays");
        let heights: Vec<f32> = (0..=50).map(|i| height(SHORE - i as f32 * 17.0, 400.0)).collect();
        assert!(heights.windows(2).all(|w| w[1] <= w[0] && w[0] - w[1] < 14.0), "{heights:?}");
    }

    #[test]
    fn nothing_stands_where_the_bridge_is() {
        assert_eq!(sunk(300.0, west_of_the_shore([SHORE - 70.0, 1400.0])), UNDER);
    }

    #[test]
    fn palmonts_hills_sink_towards_the_ones_that_are_gone() {
        let height = |y: f32| sunk(300.0, towards_the_canyon([-2000.0, y]));
        assert_eq!([height(3900.0), height(4000.0), height(5200.0)], [UNDER, UNDER, 300.0]);
        assert!(height(4400.0) < height(4700.0));
    }
}
