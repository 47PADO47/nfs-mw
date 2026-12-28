//! What stands in a section of Carbon's, for the floor its police helicopter keeps above (`docs/specs/carbon-police.md`).
//! Carbon has no height sheet, so the floor comes from the models as they load.

use std::collections::HashMap;

use blackbox_roads::Heights;
use blackbox_scenery::SceneryInstance;
use blackbox_solid::Solid;
use glam::Vec3;

use super::place::HIDDEN;
use crate::world::SectionData;

/// Models that are light or sky, which a helicopter flies through.
const AIR: [&str; 10] = [
    "SKY",
    "PAN_",
    "TRN_PANO",
    "XOU_FLARE",
    "XOU_FLOOD",
    "XOU_LIGHTBEAM",
    "XOU_SEARCHLIGHT",
    "XBU_MAYANLIGHT",
    "XOU_REFBLOCKER",
    "EXOTIC_LIGHTS",
];
/// The flag of what only shows in reflections.
const REFLECTION: u32 = 0x8_0000;
/// A model wider than this is the sea or a far backdrop, metres.
const WIDEST: f32 = 1500.0;

pub fn of(data: &SectionData) -> Heights {
    let solids: HashMap<u32, &Solid> = data.solids.iter().map(|s| (s.name_hash, s)).collect();
    let mut heights = Heights::default();
    for section in &data.scenery {
        for instance in section.instances.iter().filter(|i| stands(i)) {
            let Some(info) = section.info_of(instance) else { continue };
            if is_air(&info.name) {
                continue;
            }
            match info.solid_keys.iter().find_map(|key| solids.get(key)) {
                Some(solid) => add(&mut heights, solid, instance),
                None => add_box(&mut heights, instance),
            }
        }
    }
    heights
}

fn is_air(name: &str) -> bool {
    let name = name.to_ascii_uppercase();
    AIR.iter().any(|air| name.starts_with(air))
}

fn stands(instance: &SceneryInstance) -> bool {
    let wide = |axis: usize| instance.bbox_max[axis] - instance.bbox_min[axis];
    instance.exclude_flags & (HIDDEN | REFLECTION) == 0 && wide(0) < WIDEST && wide(1) < WIDEST
}

fn add(heights: &mut Heights, solid: &Solid, instance: &SceneryInstance) {
    let [x, y, z] = instance.rotation.map(Vec3::from_array);
    let at = Vec3::from_array(instance.position);
    let place = |[a, b, c]: [f32; 3]| at + x * a + y * b + z * c;
    for group in &solid.groups {
        let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
        for triangle in solid.indices.get(range).unwrap_or_default().as_chunks::<3>().0 {
            let corner = |i: u16| solid.vertices.get(usize::from(i) + group.base_vertex as usize);
            let [Some(a), Some(b), Some(c)] = triangle.map(corner) else { continue };
            heights.triangle([a, b, c].map(|v| place(v.position)));
        }
    }
}

/// The top of the box of a model that comes with a shared set: poles, trees and signs.
fn add_box(heights: &mut Heights, instance: &SceneryInstance) {
    let ([left, low, _], [right, high, top]) = (instance.bbox_min, instance.bbox_max);
    let corners = [[left, low], [right, low], [left, high], [right, high]].map(|[x, y]| Vec3::new(x, y, top));
    let [a, b, c, d] = corners;
    heights.triangle([a, b, c]);
    heights.triangle([b, d, c]);
}

#[cfg(test)]
mod tests {
    use blackbox_roads::HeightField;
    use glam::Vec2;

    use super::*;

    /// Over the streets the floor has to leave room to fly as Rockport's sheet does, whose floor lies 9 to 47 m above nine
    /// roads in ten and 19 m above half of them.
    #[test]
    #[ignore = "needs both games (set NFSMW_GAME_DIR and NFSC_GAME_DIR)"]
    fn the_floor_covers_palmont_and_stays_low_over_its_streets() {
        let Some(path) = std::env::var_os("NFSMW_GAME_DIR") else { return };
        let Some(carbon) = super::super::open_install(None).unwrap() else { return };
        let dir = game_install::GameDir::open(path).unwrap();
        let mut index = crate::world::WorldIndex::open(&dir, crate::world::DEFAULT_TRACK).unwrap();
        let first = index.sections.len();
        let old = index.road_network.as_ref().unwrap().segments.len();
        let sections = index.join(super::super::CarbonCity::load(&carbon).unwrap()).unwrap();
        let field = HeightField::default();
        let mut slowest = (0.0f32, String::new());
        let mut all = 0.0;
        for i in (first..index.sections.len()).filter(|&i| index.sections[i].is_spatial()) {
            let data = sections.load(i).unwrap();
            let start = std::time::Instant::now();
            field.add(of(&data));
            let took = start.elapsed().as_secs_f32() * 1000.0;
            all += took;
            if took > slowest.0 {
                slowest = (took, index.sections[i].name.clone());
            }
        }
        println!("slowest {slowest:?} ms, all {all:.0} ms");
        let net = index.road_network.as_ref().unwrap();
        let mut over = Vec::new();
        let mut bare = 0;
        for segment in &net.segments[old..] {
            let [a, b] = segment.nodes.map(|n| net.node(n).position);
            let middle = (a + b) / 2.0;
            match field.surface(Vec2::new(middle.z, -middle.x)) {
                Some(floor) => over.push((floor.height - middle.y, middle)),
                None => bare += 1,
            }
        }
        over.sort_by(|a, b| a.0.total_cmp(&b.0));
        let part = |p: f32| over[(over.len() as f32 * p) as usize];
        for p in [0.0, 0.1, 0.25, 0.5, 0.75, 0.9, 0.99] {
            println!("{p}: {:?}", part(p));
        }
        println!("{} roads, {bare} without a floor", over.len());
        assert!(bare * 50 < over.len(), "most roads have a floor");
        assert!((8.0..30.0).contains(&part(0.5).0), "the streets are open");
    }
}
