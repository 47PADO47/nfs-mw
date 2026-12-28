//! What a car touches on the roads made here: the deck, and a wall along each parapet, each wall of a tunnel and across each
//! closed road and at each barrel.

use anyhow::{Context, Result, ensure};
use blackbox_chunk::ChunkWriter;
use blackbox_collision::{
    BARRIER_TWO_SIDED, Barrier, CollisionPack, SoupOptions, SoupTriangle, read_collision_packs, write_soup_pack,
};
use glam::Vec2;

use super::line::Station;
use super::road::Road;
use super::{gore, rail, roads, routes};
use crate::world::carbon::place::to_physics;

/// How far the walls reach above and below the deck.
const WALL: [f32; 2] = [2.5, -1.0];
/// The floor under a wall across a road: how far it lies below it and how far it reaches to each side.
const FLOOR: [f32; 2] = [2.0, 1.5];

/// The collision of all of them, as the pack of section `number`: an instance and an article for each span.
pub fn build(number: u32) -> Result<CollisionPack> {
    let mut whole = CollisionPack { section: number, instances: Vec::new(), articles: Vec::new(), objects: Vec::new() };
    let spans =
        roads().into_iter().flat_map(|road| road.spans().map(move |(_, stations)| span(number, road, &stations)));
    let across = routes::CLOSED.into_iter().chain(routes::ROCK).chain(rail::barrels());
    let gore: Vec<_> = gore::floor().into_iter().map(|corners| corners.map(to_physics)).collect();
    let beside = std::iter::once_with(|| pack(number, &gore, &[]));
    for pack in spans.chain(across.map(|ends| closed(number, ends))).chain(beside) {
        let mut pack = pack?;
        for instance in &mut pack.instances {
            instance.article = whole.articles.len() as u16;
        }
        whole.instances.append(&mut pack.instances);
        whole.articles.append(&mut pack.articles);
    }
    Ok(whole)
}

fn span(number: u32, road: &Road, stations: &[Station]) -> Result<CollisionPack> {
    let edge = |s: &Station, side: f32, up: f32| to_physics(s.beside(road.half_width(s.along) * side, up));
    let deck: Vec<_> = stations
        .windows(2)
        .flat_map(|pair| {
            let [a, b] = [0, 1].map(|i| edge(&pair[i], -1.0, 0.0));
            let [c, d] = [0, 1].map(|i| edge(&pair[i], 1.0, 0.0));
            [[a, c, b], [c, d, b]]
        })
        .collect();
    let mut walls = Vec::new();
    for (index, side) in [-1.0, 1.0].into_iter().enumerate() {
        let walled = stations.windows(2).filter(|p| road.is_walled(index, (p[0].along + p[1].along) / 2.0));
        walls.extend(walled.map(|pair| [edge(&pair[0], side, WALL[0]), edge(&pair[1], side, WALL[1])]));
    }
    pack(number, &deck, &walls)
}

/// A wall across a road, or a part of it, over a strip of floor below that road: a wall has to stand on something.
fn closed(number: u32, [from, to]: [[f32; 3]; 2]) -> Result<CollisionPack> {
    let along = Vec2::new(to[0] - from[0], to[1] - from[1]).normalize_or_zero();
    let corner = |p: [f32; 3], side: f32| {
        to_physics([p[0] + along.y * side * FLOOR[1], p[1] - along.x * side * FLOOR[1], p[2] - FLOOR[0]])
    };
    let [a, b, c, d] = [corner(from, -1.0), corner(to, -1.0), corner(from, 1.0), corner(to, 1.0)];
    let up = |[x, y, z]: [f32; 3], by: f32| to_physics([x, y, z + by]);
    pack(number, &[[a, c, b], [c, d, b]], &[[up(from, WALL[0]), up(to, WALL[1])]])
}

/// The pack of one instance: a floor of triangles that face up, and walls between a high and a low corner each.
fn pack(number: u32, floor: &[[[f32; 3]; 3]], walls: &[[[f32; 3]; 2]]) -> Result<CollisionPack> {
    let surface = blackbox_attrib::vlt_hash("asphalt");
    let floor: Vec<_> = floor.iter().map(|&points| SoupTriangle { points, surface }).collect();
    let mut out = ChunkWriter::new();
    // One instance: the walls below are added to it.
    let options = SoupOptions { max_extent: f32::INFINITY, ..SoupOptions::default() };
    write_soup_pack(&mut out, number, &floor, &options).context("the deck of a road")?;
    let bytes = out.finish().context("the deck of a road")?;
    let mut packs = read_collision_packs(&bytes).context("the deck of a road")?;
    let mut pack = packs.pop().context("the deck of a road has no pack")?;
    ensure!(pack.instances.len() == 1 && pack.articles.len() == 1, "a span of a road was split");
    let instance = &mut pack.instances[0];
    pack.articles[0].barriers.extend(walls.iter().map(|wall| {
        let [p0, p1] = wall.map(|p| instance.to_local(p));
        let length = (p1[0] - p0[0]).hypot(p1[2] - p0[2]);
        Barrier { p0, p1, surface: 0, flags: BARRIER_TWO_SIDED, inv_xz_len: length.recip() }
    }));
    // Nothing over this height meets the instance: a wall over a floor that lies below the road has to fit in as well.
    instance.half_height += WALL[0] + FLOOR[0];
    Ok(pack)
}

#[cfg(test)]
mod tests {
    use blackbox_collision::{CollisionWorld, RayOptions, STRIP_UP_FACING};

    use super::*;

    #[test]
    fn a_wall_across_a_road_is_as_high_as_it_was_made() {
        let mut world = CollisionWorld::new(None);
        world.insert(closed(1, [[0.0, -5.0, 8.0], [0.0, 5.0, 8.0]]).unwrap());
        let meets = |z: f32| {
            let [from, to] = [-3.0, 3.0].map(|x| to_physics([x, 0.0, z]));
            world.ray_cast(from, to, &RayOptions { faces: false, ..RayOptions::default() }).is_some()
        };
        assert!([7.5, 8.6, 10.2].into_iter().all(meets) && !meets(11.0));
    }

    #[test]
    fn every_span_has_its_deck_and_its_walls_where_they_stand() {
        let pack = build(10_101).unwrap();
        let spans: Vec<_> = roads().into_iter().flat_map(|r| r.spans().map(move |(_, s)| (r, s))).collect();
        let across = routes::CLOSED.len() + routes::ROCK.len() + rail::barrels().len();
        assert_eq!(pack.instances.len(), spans.len() + across + 1);
        for (instance, (road, stations)) in pack.instances.iter().zip(spans) {
            let article = &pack.articles[usize::from(instance.article)];
            let middles: Vec<f32> = stations.windows(2).map(|w| (w[0].along + w[1].along) / 2.0).collect();
            let walls = (0..2).map(|side| middles.iter().filter(|&&m| road.is_walled(side, m)).count()).sum::<usize>();
            assert_eq!(article.barriers.len(), walls);
            assert!(article.strips.iter().all(|s| s.flags & STRIP_UP_FACING != 0));
        }
    }
}
