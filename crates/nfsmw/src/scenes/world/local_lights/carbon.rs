//! The lamps of Carbon's city (`docs/specs/carbon-props.md`), as this game's city fixtures. Carbon marks the head of
//! each street and park lamp with a position marker of its own type and draws lamp glass with a few `OBJ_LIGHT_`
//! textures; its lit windows and signs carry [`GLOWS_AT_NIGHT`]. Rockport's models are not touched here.

use blackbox_hash::bstring_hash;
use blackbox_solid::Solid;
use glam::Vec3;
use nfsmw_data::world::carbon::{GLOWS_AT_NIGHT, is_halo};

use super::Fixture;
use super::city::{self, Style};
use super::mounted::{self, Facet};

/// The marker type Carbon gives the head of a lamp; this game's types end at 5.
const LAMP: i32 = 6;
/// The textures of Carbon's lamp glass.
const GLASS: [&str; 7] = [
    "OBJ_LIGHT_TALLSPOTS_01_D",
    "OBJ_LIGHT_CIRCULAR_01_D",
    "OBJ_LIGHT_MULTI_01_D",
    "OBJ_LIGHT_TUNNEL_01_D",
    "OBJ_LIGHTSTREET_01_D",
    "OBJ_LIGHT_RECTANGLE_01_D",
    "OBJ_LIGHT_FLUORESCENT_01_D",
];
/// A lamp head this high lights the road; a lower one is a park or path lamp.
const STREET: f32 = 6.0;
/// Glass this low is a bollard or a wall lamp: a short pool.
const LOW: f32 = 2.5;
/// The lamps of the tunnels, those on walls, and those aimed at something. A mesh can hold the lamps of a whole block.
const TUNNEL_LAMPS: [&str; 2] = ["XOU_TUNNELLIGHT", "XOU_TUNNELCOLUMN"];
const WALL_LAMPS: [&str; 2] = ["XOU_WALLLIGHT", "XOU_LOWWALLLIGHT"];
const AIMED_LAMPS: [&str; 2] = ["XOU_SPOTA", "XOU_GROUNDLIGHT"];
/// Glass thinner than this from top to bottom lies flat in a ceiling, a lamp to each piece of it.
const FLAT: f32 = 0.1;
/// Lamps by name, as against a mast or a crane with a halo on it.
const LAMPS: [&str; 4] = ["LANTERN", "STREETLIGHT", "HANGINGLIGHT", "LIGHTHANG"];
/// Models that are nothing but the halo of something else, and signs that only throw back the light that falls on them.
const HALOS: [&str; 3] = ["XOU_FLARE", "EXOTIC_LIGHTS", "PAN "];
const ROAD_SIGNS: [&str; 20] = [
    "CALLBOX",
    "CAMPGROUND",
    "CHEVR",
    "DONOT",
    "FREEWAYENDS",
    "HIKING",
    "MEDIANPOLE",
    "NOMOTOR",
    "NOPARKING",
    "PICNIC",
    "SHARPTURN",
    "SLOW",
    "SPEED",
    "STEEP",
    "STOPSIGN",
    "STRAIGHTTURN",
    "TRAFAHEAD",
    "WARN",
    "WEIGHT",
    "YIELD",
];
/// The flood lights that stand on the ground, and where they point.
const FLOOD_LIGHT: &str = "XOU_FLOOD";
const FLOOD_AIM: Vec3 = Vec3::new(0.0, 0.634, 0.773);
/// How far in front of its glass a flood light shines from, and how high above a bollard its light hangs, metres.
const IN_FRONT: f32 = 0.25;
const ABOVE: f32 = 1.0;
/// Glass taller than this has the pole on the same texture; the lamp is this much at the top of it.
const HEAD: f32 = 1.5;
/// How far a lamp's glass may lie from its marker.
const NEAR: f32 = 1.5;
/// How far a marker may lie outside its model; one of Carbon's lies 4.6 km away.
const STRAY: f32 = 10.0;

/// Carbon's models have a lower-case letter after the kind (`XOs_`, `XOu_`, `XBu_`); Rockport's have none (`XO_`).
pub(super) fn is_carbons(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.len() > 4 && bytes[0] == b'X' && matches!(bytes[2], b'S' | b'U' | b's' | b'u') && bytes[3] == b'_'
}

/// The fixtures of Carbon's model `solid`, named `name` in upper case; `None` for a model of Rockport's.
pub(super) fn fixtures(name: &str, solid: &Solid) -> Option<Vec<Fixture>> {
    let glows = solid.groups.iter().any(glows);
    if !is_carbons(name) {
        return glows.then(|| glow(solid).into_iter().collect());
    }
    let panes = || glass(solid).iter().map(|pane| mounted::points(pane)).collect::<Vec<_>>();
    let lamps_of = |light: fn(&[Facet]) -> Option<Fixture>| {
        glass(solid).into_iter().flat_map(mounted::pieces).filter_map(|lamp| light(&lamp)).collect::<Vec<_>>()
    };
    if let Some(mut blinkers) = super::roadside::fixtures(name, solid) {
        blinkers.extend(glows.then(|| glow(solid)).flatten());
        return Some(blinkers);
    }
    let is = |lamps: &[&str]| lamps.iter().any(|lamp| name.starts_with(lamp));
    let mut lights = match name {
        _ if name.starts_with(FLOOD_LIGHT) => panes().iter().filter_map(|pane| flood(name, pane)).collect(),
        _ if is(&TUNNEL_LAMPS) => lamps_of(mounted::tube),
        _ if is(&WALL_LAMPS) => lamps_of(mounted::wall),
        _ if is(&AIMED_LAMPS) => lamps_of(mounted::aimed),
        _ => lights(&lamps(solid), &split(glass(solid))),
    };
    if lights.is_empty() {
        lights = halos(name, solid);
    }
    if glows {
        lights.extend(glow(solid));
    }
    Some(lights)
}

/// The heads of the lamps, in model space without the pivot.
fn lamps(solid: &Solid) -> Vec<Vec3> {
    let pivot = Vec3::from_slice(&solid.transform[12..15]);
    let low = Vec3::from_array(solid.bounds_min) - Vec3::splat(STRAY);
    let high = Vec3::from_array(solid.bounds_max) + Vec3::splat(STRAY);
    let near = |p: &Vec3| p.is_finite() && p.cmpge(low).all() && p.cmple(high).all();
    solid
        .markers
        .iter()
        .filter(|m| m.int_param == LAMP)
        .map(|m| Vec3::from_array(m.translation()) - pivot)
        .filter(near)
        .collect()
}

/// The corners of the triangles of each group of lamp glass.
fn glass(solid: &Solid) -> Vec<Vec<Facet>> {
    let textures: Vec<u32> = GLASS.iter().map(|name| bstring_hash(name)).collect();
    let mut panes = Vec::new();
    for group in &solid.groups {
        if !group.diffuse_texture(solid).is_some_and(|t| textures.contains(&t)) {
            continue;
        }
        panes.push(mounted::facets(solid, group));
    }
    panes.retain(|pane| !pane.is_empty());
    panes
}

/// The glass of each lamp. A ceiling holds many; elsewhere a piece may be part of the pole.
fn split(panes: Vec<Vec<Facet>>) -> Vec<Vec<Vec3>> {
    let pieces = |pane: Vec<Facet>| {
        let (low, high) = extent(&mounted::points(&pane));
        match high.z - low.z < FLAT {
            true => mounted::pieces(pane),
            false => vec![pane],
        }
    };
    panes.into_iter().flat_map(pieces).map(|piece| mounted::points(&piece)).collect()
}

/// A light in each halo of a lamp whose glass this game cannot pick out.
fn halos(name: &str, solid: &Solid) -> Vec<Fixture> {
    if !LAMPS.iter().any(|lamp| name.contains(lamp)) {
        return Vec::new();
    }
    let cards = solid.groups.iter().filter(|group| group.diffuse_texture(solid).is_some_and(is_halo));
    let light = |halo: &Vec<Facet>| {
        let at = centre(&mounted::points(halo));
        bare(if at.z >= STREET { Style::Road } else { Style::Globe }, at)
    };
    cards.flat_map(|group| mounted::pieces(mounted::facets(solid, group))).filter_map(|halo| light(&halo)).collect()
}

/// Whether the sign panels of a model of Carbon's give off light, so that the street gets some of it.
pub(super) fn sign_shines(name: &str, texture: u32) -> bool {
    let name = name.to_ascii_uppercase();
    let sign = name.strip_prefix("XSS_").or_else(|| name.strip_prefix("XSU_"));
    let reflector = sign.is_some_and(|kind| ROAD_SIGNS.iter().any(|road| kind.starts_with(road)));
    let lamp = is_halo(texture) && (name.starts_with("XO") || HALOS.iter().any(|halo| name.starts_with(halo)));
    !reflector && !lamp
}

fn extent(points: &[Vec3]) -> (Vec3, Vec3) {
    let low = points.iter().copied().fold(Vec3::INFINITY, Vec3::min);
    (low, points.iter().copied().fold(Vec3::NEG_INFINITY, Vec3::max))
}

fn centre(points: &[Vec3]) -> Vec3 {
    let (low, high) = extent(points);
    (low + high) * 0.5
}

/// A light for each lamp head, shaped by the glass beside it; without heads, one for each piece of glass.
fn lights(lamps: &[Vec3], glass: &[Vec<Vec3>]) -> Vec<Fixture> {
    if lamps.is_empty() {
        return glass.iter().filter_map(|pane| low_lamp(pane.clone())).collect();
    }
    lamps
        .iter()
        .filter_map(|&at| {
            let style = match at.z >= STREET {
                true => Style::Road,
                false => Style::Globe,
            };
            match glass.iter().find(|pane| centre(pane).distance(at) < NEAR) {
                Some(pane) => city::source(style, pane.clone()),
                None => bare(style, at),
            }
        })
        .collect()
}

/// A lamp whose glass this game cannot pick out: the light hangs just under the marker.
fn bare(style: Style, at: Vec3) -> Option<Fixture> {
    let mut lamp = city::source(style, vec![at - Vec3::splat(0.15), at + Vec3::splat(0.15)])?;
    lamp.lens = None;
    Some(lamp)
}

/// A lamp without a marker: a bollard on the ground, a small one on a wall or a ceiling, or the head of a pole.
fn low_lamp(mut pane: Vec<Vec3>) -> Option<Fixture> {
    let top = pane.iter().map(|p| p.z).fold(f32::NEG_INFINITY, f32::max);
    let bottom = pane.iter().map(|p| p.z).fold(f32::INFINITY, f32::min);
    if top >= LOW {
        if top - bottom > HEAD {
            pane = pane
                .as_chunks::<3>()
                .0
                .iter()
                .filter(|t| t.iter().all(|p| p.z > top - HEAD))
                .flatten()
                .copied()
                .collect();
        }
        return city::source(Style::Globe, pane);
    }
    if !(HEAD / 3.0..LOW).contains(&top) {
        return city::source(Style::Shelter, pane);
    }
    let mut lamp = city::source(Style::Bollard, pane)?;
    lamp.position.z = top + ABOVE;
    Some(lamp)
}

/// A real light in the place of a flood light's painted beam. Its housing is on the texture of its glass: the glass is what
/// faces the way it shines.
fn flood(name: &str, housing: &[Vec3]) -> Option<Fixture> {
    let style = match name.contains("BLUE") {
        true => Style::UplightCool,
        false => Style::UplightWarm,
    };
    let along = |p: &Vec3| p.dot(FLOOD_AIM);
    let front = housing.iter().map(along).fold(f32::NEG_INFINITY, f32::max);
    let faces = |[a, b, c]: &&[Vec3; 3]| {
        let normal = (*b - *a).cross(*c - *a).normalize_or_zero();
        normal.dot(FLOOD_AIM).abs() > 0.8 && along(a) > front - 0.3
    };
    let glass: Vec<Vec3> = housing.as_chunks::<3>().0.iter().filter(faces).flatten().copied().collect();
    let from = match glass.is_empty() {
        true => housing,
        false => &glass,
    };
    let middle = centre(from);
    let mut lamp = city::source(style, from.to_vec())?;
    lamp.direction = FLOOD_AIM;
    lamp.position = middle + FLOOD_AIM * (front - along(&middle) + IN_FRONT);
    Some(lamp)
}

/// No light, only what makes the placement's lit windows and signs glow at night.
fn glow(solid: &Solid) -> Option<Fixture> {
    let middle = (Vec3::from_array(solid.bounds_min) + Vec3::from_array(solid.bounds_max)) * 0.5;
    let mut sign = city::source(Style::Sign, vec![middle])?;
    sign.fixed = true;
    Some(sign)
}

/// Whether a group is one of Carbon's that glows at night.
pub(in crate::scenes::world) fn glows(group: &blackbox_solid::ShadingGroup) -> bool {
    group.flags & GLOWS_AT_NIGHT != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pane(centre: Vec3) -> Vec<Vec3> {
        vec![
            centre + Vec3::new(-0.2, -0.2, 0.0),
            centre + Vec3::new(0.2, -0.2, 0.0),
            centre + Vec3::new(0.0, 0.2, 0.05),
        ]
    }

    #[test]
    fn only_carbons_models_are_read_here() {
        assert!(is_carbons("XOS_STREETLIGHTD_1B_00") && is_carbons("XBU_SKYLIGHTA_1B_00"));
        assert!(!is_carbons("XO_STREETLIGHTD_1B_00") && !is_carbons("XS_SPEED35_1B_00") && !is_carbons("TRN_X"));
    }

    #[test]
    fn a_tall_lamp_lights_the_road_from_its_glass() {
        let head = Vec3::new(0.0, -6.05, 12.9);
        let lights = lights(&[head], &[pane(Vec3::new(0.0, -6.0, 13.0)), pane(Vec3::new(0.0, 0.0, 1.0))]);
        assert_eq!(lights.len(), 1);
        let lamp = &lights[0];
        assert_eq!(lamp.style, Style::Road);
        assert!(lamp.street && lamp.lens.is_some() && lamp.direction == Vec3::NEG_Z);
        assert!(lamp.position.distance(head) < 0.5, "{:?}", lamp.position);
    }

    #[test]
    fn a_park_lamp_without_glass_hangs_under_its_marker() {
        let lights = lights(&[Vec3::new(0.0, 0.0, 4.5)], &[]);
        assert_eq!(lights.len(), 1);
        assert_eq!(lights[0].style, Style::Globe);
        assert!(lights[0].lens.is_none() && lights[0].position.z < 4.5);
    }

    #[test]
    fn glass_without_a_marker_is_a_low_lamp() {
        let at = |z: f32| pane(Vec3::new(0.0, 0.0, z));
        let lights = lights(&[], &[at(0.0), at(0.9), at(4.0), [at(0.0), at(9.0)].concat()]);
        let styles = [Style::Shelter, Style::Bollard, Style::Globe, Style::Globe];
        assert_eq!(lights.iter().map(|l| l.style).collect::<Vec<_>>(), styles);
        assert!(lights[1].position.z > 1.5, "a bollard does not burn the ground");
        assert!(lights[3].position.z > 8.0, "the light is at the head of the pole");
    }

    #[test]
    fn a_flood_light_shines_up_from_its_glass() {
        let side = FLOOD_AIM.cross(Vec3::X);
        let glass = [FLOOD_AIM - Vec3::X * 0.2, FLOOD_AIM + Vec3::X * 0.2, FLOOD_AIM + side * 0.2];
        let foot = [Vec3::ZERO, Vec3::X * 0.2, Vec3::Y * 0.2];
        let housing = [glass, foot].concat();
        let warm = flood("XOU_FLOODBEAMAMBER_1B_00", &housing).unwrap();
        assert_eq!((warm.style, warm.direction), (Style::UplightWarm, FLOOD_AIM));
        assert_eq!(warm.lens.as_ref().map(|l| l.len()), Some(3), "only the glass glows");
        assert!(warm.position.dot(FLOOD_AIM) > 1.2, "in front of the glass");
        assert_eq!(flood("XOU_FLOODSTARBLUE_1B_00", &housing).unwrap().style, Style::UplightCool);
    }
}
