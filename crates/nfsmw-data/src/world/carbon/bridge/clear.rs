//! Making room for the roads made here: what stands in their way goes, the ground is pressed down under a deck in the open,
//! and it is opened where a tunnel runs through it.

use std::collections::HashMap;

use blackbox_collision::{CollisionPack, Instance, VERT_SCALE};
use blackbox_solid::Solid;

use super::cut::subdivide;
use super::stretch;
use super::way::{self, Kind, UNDER, Way};
use crate::world::SectionData;
use crate::world::carbon::place::{HIDDEN, to_map};

/// How the names of the ground's models begin: roads, their edges and the land beside them. The rest stands on it.
const GROUND: [&str; 6] = ["RD_", "TD_", "TN_", "TRN_", "SHD_", "PAN_"];
/// What is named like the ground but stands on it: barriers, many times over from one model, and the wires over the canyon.
const STANDING: [&str; 2] = ["TN_HighwayBarrier", WIRES];
/// They hang high over the roads made here, in one model with those far beside them: only their shape counts.
const WIRES: &str = "TN_CTDriftE_PowerLine";
/// The roads of both games among the ground, with the shadows and the lines drawn on them.
const ROAD: [&str; 5] = ["RD_", "TRN_CT_Road", "SHD_CT_Road", "TN_CTDriftE_Skidmark", "TRN_CT_Skid"];
/// How far a road that is there may lie from the deck that slides under it, metres.
const SAME: f32 = 0.6;
/// The height over a deck that nothing may hang in.
const CAR_ROOM: f32 = 4.5;
const TREELINE: &str = "Treeline";

/// Clears what stands in the way in a section, in this world's places. Its collision is [`collision`]'s.
pub fn clear(data: &mut SectionData) {
    scenery(data);
    data.spawners.retain(|s| !stands_in_the_way(to_map(s.position)));
}

fn stands_in_the_way(p: [f32; 3]) -> bool {
    way::at([p[0], p[1]])
        .is_some_and(|way| way.is_clear() && p[2] < way.top && (way.kind != Kind::Bored || p[2] > way.deck - UNDER))
}

fn scenery(data: &mut SectionData) {
    let mut solids: HashMap<u32, usize> = HashMap::new();
    for (at, solid) in data.solids.iter().enumerate() {
        solids.entry(solid.name_hash).or_insert(at);
    }
    for section in &mut data.scenery {
        for instance in &mut section.instances {
            let flat = |p: [f32; 3]| [p[0], p[1]];
            if !way::near(flat(instance.bbox_min), flat(instance.bbox_max)) {
                continue;
            }
            let Some(info) = section.infos.get(instance.info_index as usize) else { continue };
            let named = |starts: &[&str]| starts.iter().any(|start| info.name.starts_with(start));
            if !named(&GROUND) || named(&STANDING) {
                let to_world = glam::Mat4::from_cols_array_2d(&instance.matrix_columns());
                let bounds = [instance.bbox_min, instance.bbox_max];
                let at_hand = info.solid_keys.iter().find_map(|key| solids.get(key));
                let on_deck = match at_hand {
                    Some(&at) => shape_in_the_way(&data.solids[at], &to_world),
                    None => stands_on_deck(&info.name, instance.position, bounds),
                };
                if on_deck || !info.name.starts_with(WIRES) && box_in_the_way(bounds, at_hand.is_some()) {
                    instance.exclude_flags |= HIDDEN;
                }
                continue;
            }
            let columns = instance.matrix_columns();
            let road = named(&ROAD);
            for at in info.solid_keys.iter().filter_map(|key| solids.get(key)) {
                open(&mut data.solids[*at], &glam::Mat4::from_cols_array_2d(&columns), road);
            }
        }
    }
}

/// Whether a box has a corner, the middle of a side or its centre in the way of a road that makes its own room. One that
/// lies on a road has bridges and lamps over it: there the shape counts, and it does over a tunnel where it is at hand, as a
/// row of trees on the hill has a box down to its foot.
fn box_in_the_way([low, high]: [[f32; 3]; 2], shape_at_hand: bool) -> bool {
    let counts = |way: &Way| match way.kind {
        Kind::Laid => false,
        Kind::Bored => !shape_at_hand,
        Kind::Open | Kind::Beside => true,
    };
    ways_at([low, high]).iter().any(|way| counts(way) && low[2] < way.top && high[2] > way.deck - UNDER)
}

/// The same for a model of the shared sets on a deck that lies on a road, whose shape is not at hand. What is taller than a
/// car has room for is a tree or a post, which is where its foot is; but a card of trees is as wide as its box.
fn stands_on_deck(name: &str, foot: [f32; 3], [low, high]: [[f32; 3]; 2]) -> bool {
    let laid = |way: &Way| way.kind == Kind::Laid && way.is_clear();
    if high[2] - low[2] > CAR_ROOM && !name.contains(TREELINE) {
        return way::at([foot[0], foot[1]]).is_some_and(|way| laid(&way) && low[2] < way.deck + CAR_ROOM);
    }
    ways_at([low, high]).iter().any(|way| laid(way) && low[2] < way.deck + CAR_ROOM && high[2] > way.deck)
}

/// The ways at the corners of a box, the middles of its sides and its centre.
fn ways_at([low, high]: [[f32; 3]; 2]) -> Vec<Way> {
    let across = |i: usize, step: usize| low[i] + (high[i] - low[i]) * step as f32 / 2.0;
    (0..9).filter_map(|n| way::at([across(0, n % 3), across(1, n / 3)])).collect()
}

/// Whether any of a model stands on a deck, or hangs too low over it for a car. In a tunnel its whole height counts.
fn shape_in_the_way(solid: &Solid, to_world: &glam::Mat4) -> bool {
    let place = |i: usize| solid.vertices.get(i).map(|v| to_world.transform_point3(v.position.into()));
    solid.groups.iter().any(|group| {
        let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
        let triangles = solid.indices.get(range).unwrap_or(&[]).as_chunks::<3>().0;
        triangles.iter().any(|t| {
            let [a, b, c] = t.map(|i| place(usize::from(i) + group.base_vertex as usize));
            let (Some(a), Some(b), Some(c)) = (a, b, c) else { return false };
            let (low, high) = (a.min(b).min(c), a.max(b).max(c));
            way::near([low.x, low.y], [high.x, high.y])
                && over([a, b, c], ((high - low).max_element().ceil() as usize).clamp(1, 24)).any(|p| {
                    way::at([p.x, p.y]).is_some_and(|way| {
                        let top = if way.kind == Kind::Bored { way.top } else { way.deck + CAR_ROOM };
                        way.is_clear() && (way.deck..top).contains(&p.z)
                    })
                })
        })
    })
}

/// Places all over a triangle, `parts` along each side.
fn over([a, b, c]: [glam::Vec3; 3], parts: usize) -> impl Iterator<Item = glam::Vec3> {
    (0..=parts).flat_map(move |i| (0..=parts - i).map(move |j| (i, j))).map(move |(i, j)| {
        let (u, v) = (i as f32 / parts as f32, j as f32 / parts as f32);
        a + (b - a) * u + (c - a) * v
    })
}

/// Presses the ground `solid`, cut finely there, down under the deck, and takes out the triangles that still cut through the
/// way.
fn open(solid: &mut Solid, to_world: &glam::Mat4, road: bool) {
    let to_local = to_world.inverse();
    subdivide(solid, |p| to_world.transform_point3(p.into()).to_array());
    let before: Vec<_> = solid.vertices.iter().map(|v| to_world.transform_point3(v.position.into())).collect();
    let mut points = before.clone();
    for (point, vertex) in points.iter_mut().zip(&mut solid.vertices) {
        let Some(way) = way::at([point.x, point.y]).filter(|way| way.kind != Kind::Bored) else { continue };
        if stays(way, *point, road) || !(way.floor()..way.top).contains(&point.z) {
            continue;
        }
        point.z = way.floor();
        vertex.position = to_local.transform_point3(*point).to_array();
    }
    if !road {
        let drops: Vec<_> = before.iter().zip(&points).map(|(from, to)| from.z - to.z).collect();
        stretch::follow(solid, &before, &drops);
    }
    for group in &solid.groups {
        let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
        let Some(indices) = solid.indices.get_mut(range) else { continue };
        for triangle in indices.as_chunks_mut::<3>().0 {
            let corner = |i: usize| points.get(usize::from(triangle[i]) + group.base_vertex as usize).copied();
            let (Some(a), Some(b), Some(c)) = (corner(0), corner(1), corner(2)) else { continue };
            if cuts([a, b, c], road) {
                triangle[1] = triangle[0];
                triangle[2] = triangle[0];
            }
        }
    }
}

/// Whether a point of the ground is on a road that is there, which the deck slides under.
fn stays(way: Way, p: glam::Vec3, road: bool) -> bool {
    match way.kind {
        Kind::Beside => road && (p.z - way.deck).abs() < SAME,
        Kind::Laid | Kind::Open | Kind::Bored => false,
    }
}

/// Whether a triangle rises through the deck between its corners.
fn cuts(corners: [glam::Vec3; 3], road: bool) -> bool {
    const PARTS: usize = 12;
    over(corners, PARTS).any(|p| {
        // On the margin the ground may rise: that is the slope of the cutting. A road the deck lies on is just below it.
        way::at([p.x, p.y]).is_some_and(|way| {
            let under = if way.kind == Kind::Laid { 0.0 } else { 0.1 };
            let across = way.on_deck || way.kind == Kind::Bored;
            across && (way.deck - under..way.top).contains(&p.z) && !stays(way, p, road)
        })
    })
}

/// Clears the way through what a car touches: the walls across it go, and the ground is pressed down like the one drawn.
/// True when anything was in the way.
pub fn collision(pack: &mut CollisionPack) -> bool {
    let mut any = false;
    for at in 0..pack.instances.len() {
        let instance = pack.instances[at].clone();
        let (centre, radius) = (to_map(instance.position()), instance.broad_radius());
        if !way::near([0, 1].map(|i| centre[i] - radius), [0, 1].map(|i| centre[i] + radius)) {
            continue;
        }
        let Some(old) = pack.articles.get(usize::from(instance.article)) else { continue };
        let mut article = old.clone();
        article.barriers.retain(|b| !wall_in_the_way(instance.to_world(b.p0), instance.to_world(b.p1)));
        let mut moved = article.barriers.len() != old.barriers.len();
        for strip in &mut article.strips {
            let mut deepest = 0.0f32;
            for i in 0..strip.verts.len() {
                let p = to_map(instance.to_world(strip.point(i)));
                let Some(over) = above_floor(&instance, p) else { continue };
                strip.verts[i].y = strip.verts[i].y.saturating_sub((over * VERT_SCALE).ceil().min(32_000.0) as i16);
                deepest = deepest.max(over);
            }
            strip.radius += deepest;
            moved |= deepest > 0.0;
        }
        if !moved {
            continue;
        }
        any = true;
        // An article of its own: other instances may share the old one.
        pack.instances[at].article = pack.articles.len() as u16;
        pack.articles.push(article);
    }
    any
}

/// How far a point of upright ground stands above the floor a road in the open needs.
fn above_floor(instance: &Instance, p: [f32; 3]) -> Option<f32> {
    let way = way::at([p[0], p[1]])?;
    let over = p[2] - way.floor();
    // A road the deck slides under is driven on: it stays.
    let pressed = match way.kind {
        Kind::Open => true,
        Kind::Laid => way.on_deck,
        Kind::Beside => over > UNDER + SAME,
        Kind::Bored => false,
    };
    let in_the_way = !instance.needs_cross() && pressed && (0.0..way.top - way.deck).contains(&over);
    in_the_way.then_some(over)
}

fn wall_in_the_way(a: [f32; 3], b: [f32; 3]) -> bool {
    let (a, b) = (to_map(a), to_map(b));
    (0..=8).any(|i| {
        let t = i as f32 / 8.0;
        let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
        // A wall along the very edge stays: the parapet stands there as well.
        way::at(p).is_some_and(|w| {
            w.on_deck && w.is_clear() && a[2].min(b[2]) < w.deck + 2.0 && a[2].max(b[2]) > w.deck - 0.2
        })
    })
}
