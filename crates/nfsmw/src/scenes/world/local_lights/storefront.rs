//! The light that shop windows and signs throw on the street, worked out from the glass and the sign panels of a model.
use super::fixtures::group_indices;
use super::shop_signs::{self, Lighting};
use super::swatch::Swatch;
use super::{carbon, rooms::Room};
use blackbox_solid::{ShadingGroup, Solid};
use glam::{Vec2, Vec3, Vec4};
use std::collections::HashMap;

/// The effect of world glazing.
const GLASS: u32 = 5;
/// Glass this far above the lowest glass of a model still lights the street, metres.
const STREET_GLASS: f32 = 4.5;
/// A window light hangs no higher than this above the lowest glass.
const WINDOW_HEIGHT: f32 = 2.6;
/// Width of the stretch of a front that shares a light, for windows and for signs.
const BAY: f32 = 6.0;
const PANEL: f32 = 9.0;
/// A sign whose foot is higher above its model's foot does not reach the street.
const SIGN_HEIGHT: f32 = 14.0;
/// The smallest triangle of a sign or a window that counts, and of a lamp, square metres.
const LEAST: f32 = 0.05;
const LEAST_LENS: f32 = 0.002;
/// A surface made to glow that is smaller than this is a lamp: bright for its size.
const LAMP: f32 = 0.8;
/// How far such a lamp reaches, metres.
const LAMP_RANGE: f32 = 22.0;
/// A side of a lamp smaller than this share of its largest one glows, but lights nothing.
const LAMP_SIDE: f32 = 0.6;
/// The most lights of a model.
const MOST: usize = 24;

/// One light of a front, in the frame of its model.
#[derive(Clone, Copy, Debug)]
pub(in crate::scenes::world) struct Front {
    pub position: Vec3,
    pub direction: Vec3,
    pub colour: Vec3,
    pub range: f32,
    /// The room behind a window, which decides whether and how it is lit.
    pub room: Option<Room>,
}

/// What a model gives off at night.
#[derive(Clone, Debug, Default)]
pub(in crate::scenes::world) struct Fronts {
    pub lights: Vec<Front>,
    /// Emission of the model's own sign panels, so that a white sign and a dark one read equally well.
    pub panel: Option<f32>,
}

struct Pane {
    p: [Vec3; 3],
    uv: [Vec2; 3],
    normal: Vec3,
    area: f32,
}

/// What gathers in one stretch of a front.
struct Bay {
    weight: f32,
    at: Vec3,
    colour: Vec3,
    normal: Vec3,
    low: f32,
    largest: f32,
    room: Option<Room>,
}

fn panes(solid: &Solid, group: &ShadingGroup, least: f32) -> Vec<Pane> {
    let Some(indices) = group_indices(solid, group) else { return Vec::new() };
    let base = group.base_vertex as usize;
    let pane = |triangle: &[u16; 3]| {
        let [a, b, c] = triangle.map(|i| solid.vertices.get(base + usize::from(i)));
        let corners = [a?, b?, c?];
        let p = corners.map(|v| Vec3::from_array(v.position));
        let across = (p[1] - p[0]).cross(p[2] - p[0]);
        let facing: Vec3 = corners.iter().map(|v| Vec3::from_array(v.normal)).sum();
        // The winding of the scenery is not to be trusted where it carries normals.
        let normal = across.try_normalize()? * if facing.dot(across) < 0.0 { -1.0 } else { 1.0 };
        let pane = Pane { p, uv: corners.map(|v| Vec2::from_array(v.uv)), normal, area: across.length() * 0.5 };
        (pane.area > least && pane.area.is_finite() && normal.z.abs() < 0.5).then_some(pane)
    };
    indices.as_chunks::<3>().0.iter().filter_map(pane).collect()
}

impl Pane {
    fn low(&self) -> f32 {
        self.p.iter().map(|p| p.z).fold(f32::INFINITY, f32::min)
    }

    fn mean(&self, swatch: &Swatch, value: impl Fn(Vec4) -> Vec4) -> Vec4 {
        let low = self.uv.iter().copied().fold(Vec2::INFINITY, Vec2::min);
        let high = self.uv.iter().copied().fold(Vec2::NEG_INFINITY, Vec2::max);
        swatch.mean(low, high, value)
    }

    /// The stretches of `width` metres it covers: the number of each, and a point in the middle.
    fn stretches(&self, width: f32) -> impl Iterator<Item = (i32, Vec3)> + '_ {
        let along = Vec3::new(-self.normal.y, self.normal.x, 0.0).normalize_or_zero();
        let u = self.p.map(|p| p.dot(along));
        let (first, last) = (u[0].min(u[1]).min(u[2]), u[0].max(u[1]).max(u[2]));
        let count = ((last - first) / width).round().clamp(1.0, 16.0);
        let middle = (self.p[0] + self.p[1] + self.p[2]) / 3.0;
        (0..count as u32).map(move |i| {
            let at = first + (last - first) * (i as f32 + 0.5) / count;
            ((at / width).floor() as i32, middle + along * (at - middle.dot(along)))
        })
    }

    fn key(&self, stretch: i32) -> [i32; 4] {
        let facing = (self.normal.truncate() * 4.0).round();
        [facing.x as i32, facing.y as i32, (self.p[0].dot(self.normal) / 3.0).floor() as i32, stretch]
    }
}

fn gather(bays: &mut HashMap<[i32; 4], Bay>, pane: &Pane, width: f32, weight: f32, colour: Vec3, room: bool) {
    let count = pane.stretches(width).count().max(1) as f32;
    let share = weight / count;
    for (stretch, at) in pane.stretches(width) {
        let bay = bays.entry(pane.key(stretch)).or_insert_with(|| Bay {
            weight: 0.0,
            at: Vec3::ZERO,
            colour: Vec3::ZERO,
            normal: pane.normal,
            low: f32::INFINITY,
            largest: 0.0,
            room: None,
        });
        bay.weight += share;
        bay.at += at * share;
        bay.colour += colour * share;
        bay.low = bay.low.min(pane.low());
        // The largest pane of a stretch says which room is behind it.
        if room && share > bay.largest {
            bay.largest = share;
            bay.room = Room::behind(pane.p, pane.uv, at);
        }
    }
}

/// How much of its lamps a window texture lets through; `window.wgsl` lights the glass by the same measure.
fn lit_share(texel: Vec4) -> Vec4 {
    let luminance = texel.truncate().dot(Vec3::new(0.299, 0.587, 0.114));
    Vec4::splat((0.30 * luminance.sqrt() + 1.5 * luminance) * texel.w)
}

fn windows(solid: &Solid, swatch: &impl Fn(u32) -> Option<Swatch>) -> Vec<Front> {
    let mut glass = Vec::new();
    for group in solid.groups.iter().filter(|group| group.effect_id == GLASS) {
        let Some(swatch) = group.diffuse_texture(solid).and_then(swatch) else { continue };
        glass.extend(panes(solid, group, LEAST).into_iter().map(|pane| (pane.mean(&swatch, lit_share).x, pane)));
    }
    let foot = glass.iter().map(|(_, pane)| pane.low()).fold(f32::INFINITY, f32::min);
    let mut bays = HashMap::new();
    for (share, pane) in glass.iter().filter(|(share, pane)| *share > 0.02 && pane.low() < foot + STREET_GLASS) {
        gather(&mut bays, pane, BAY, pane.area * share, Vec3::ZERO, true);
    }
    let light = |bay: &Bay| {
        let at = bay.at / bay.weight;
        Some(Front {
            position: at.with_z(at.z.min(foot + WINDOW_HEIGHT)) + bay.normal.with_z(0.0) * 0.45,
            direction: (bay.normal.with_z(0.0).normalize_or_zero() - Vec3::Z * 0.55).normalize(),
            colour: Vec3::splat(2.2 * (0.35 + bay.weight * 0.22).min(1.0)),
            range: 16.0,
            room: Some(bay.room?),
        })
    };
    brightest(&bays, 0.5).filter_map(light).collect()
}

fn brightest(bays: &HashMap<[i32; 4], Bay>, least: f32) -> impl Iterator<Item = &Bay> {
    let mut sorted: Vec<_> = bays.iter().filter(|(_, bay)| bay.weight > least).collect();
    sorted.sort_by(|a, b| b.1.weight.total_cmp(&a.1.weight).then(a.0.cmp(b.0)));
    sorted.into_iter().take(MOST).map(|(_, bay)| bay)
}

/// The colour of a sign as a lamp: its hue, a little stronger than the paint.
fn hue(mean: Vec3) -> Vec3 {
    let peak = mean.max_element().max(0.05);
    (mean / peak).powf(1.4)
}

fn signs(solid: &Solid, swatch: &impl Fn(u32) -> Option<Swatch>) -> Fronts {
    let mut bays = HashMap::new();
    let (mut painted, mut area) = (0.0, 0.0);
    // Palmont draws many small glowing details; only a mod's models have lamps of this kind.
    let lamps = !carbon::is_carbons(&solid.name) && solid.groups.iter().any(carbon::glows);
    let least = if lamps { LEAST_LENS } else { LEAST };
    let own = |group: &ShadingGroup| group.diffuse_texture(solid).and_then(shop_signs::sign);
    for group in &solid.groups {
        let glows = carbon::glows(group);
        let sign = own(group);
        let shines = || group.diffuse_texture(solid).is_none_or(|t| carbon::sign_shines(&solid.name, t));
        if group.effect_id != 0 || (sign.is_none() && !(glows && shines())) {
            continue;
        }
        let Some(swatch) = group.diffuse_texture(solid).and_then(swatch) else { continue };
        for pane in panes(solid, group, least) {
            let mean = pane.mean(&swatch, |v| (v.truncate() * v.w).extend(v.w)).truncate();
            if sign.is_some() {
                painted += mean.dot(Vec3::new(0.299, 0.587, 0.114)) * pane.area;
                area += pane.area;
            }
            if sign != Some(Lighting::Lamps) {
                gather(&mut bays, &pane, PANEL, pane.area, mean, false);
            }
        }
    }
    let foot = solid.bounds_min[2];
    let largest = bays.values().map(|bay| bay.weight).fold(0.0, f32::max);
    let lamp = lamps && largest < LAMP;
    let least = if lamp { largest * LAMP_SIDE } else { LAMP };
    let light = |bay: &Bay| {
        let mean = bay.colour / bay.weight;
        // A lamp shines as a sign of two metres does.
        let size = if lamp { 2.0 } else { bay.weight.sqrt() };
        Some(Front {
            position: (bay.at / bay.weight).with_z(bay.low) + bay.normal * 0.5,
            direction: (bay.normal.with_z(0.0).normalize_or_zero() - Vec3::Z * 0.8).normalize(),
            colour: hue(mean) * (0.42 * size).clamp(0.5, 1.8) * (mean.max_element() * 2.5).min(1.0),
            range: if lamp { LAMP_RANGE } else { (10.0 + 2.0 * size).min(24.0) },
            room: None,
        })
    };
    let lights = brightest(&bays, least).filter(|bay| bay.low < foot + SIGN_HEIGHT).filter_map(light).collect();
    Fronts { lights, panel: (area > 0.0).then_some(0.50 / (0.60 + painted / area)) }
}

impl Fronts {
    /// The night lights of `solid`; `swatch` finds the small copy of a texture.
    pub(in crate::scenes::world) fn read(solid: &Solid, swatch: impl Fn(u32) -> Option<Swatch>) -> Self {
        if solid.name.starts_with("SKY") || solid.name.starts_with("PAN_") {
            return Self::default();
        }
        let mut fronts = signs(solid, &swatch);
        fronts.lights.extend(windows(solid, &swatch));
        fronts
    }

    pub(in crate::scenes::world) fn is_empty(&self) -> bool {
        self.lights.is_empty() && self.panel.is_none()
    }
}

#[cfg(test)]
#[path = "storefront_tests.rs"]
mod tests;
