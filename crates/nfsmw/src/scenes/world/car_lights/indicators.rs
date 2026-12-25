//! Where a car's indicators are. The models have no marker for them, but many show an amber lens in their lamp art. A lens
//! near a lamp marker is found by its colour; a model without one signals with the outer end of the lamp itself, as cars
//! with a shared lens do.

use std::collections::HashMap;

use glam::{Mat4, Vec2, Vec3};
use nfsmw_data::car::CarModel;

use super::{Kind, Lamp};

/// How far from the marker of the lamp a lens may be, metres: along the car, across it and up.
const SEARCH: Vec3 = Vec3::new(0.70, 0.55, 0.42);
/// The smallest amber area that is a lens (m²), and the largest extent (m): a yellow car body is not one.
const LEAST_AREA: f32 = 0.0020;
const MOST_EXTENT: f32 = 0.45;
/// Triangles are sampled at points about this far apart, at most this many along an edge.
const SAMPLE: f32 = 0.02;
const MOST_SAMPLES: usize = 12;
/// How far the lamp of a car without an amber lens is moved to the outside, metres.
const OUTWARD: f32 = 0.10;
const FALLBACK_HALF: Vec2 = Vec2::new(0.07, 0.045);

/// One indicator lamp, in the car model's frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Indicator {
    pub at: Vec3,
    pub direction: Vec3,
    pub left: bool,
    /// Half the width and height of the lens, metres.
    pub half: Vec2,
    /// The damage bits of the lamp it belongs to.
    pub flags: u32,
    /// It has a lens of its own.
    pub lens: bool,
}

/// Amber lens art, not the red or the clear part beside it.
fn is_amber(p: &[u8]) -> bool {
    let [r, g, b] = [p[0], p[1], p[2]].map(|c| f32::from(c) / 255.0);
    r > 0.38 && g > 0.28 * r && g < 0.72 * r && b < 0.45 * g + 0.03
}

/// The indicators beside the head and tail lamps in `lamps`. Only a model of the traffic (`search`) is looked over for
/// lenses.
pub(super) fn find(model: &CarModel, lamps: &[Lamp], search: bool) -> Vec<Indicator> {
    let hosts: Vec<&Lamp> =
        lamps.iter().filter(|l| matches!(l.kind, Kind::Head | Kind::Tail) && l.at.y.abs() > 0.2).collect();
    let lenses = match search {
        true => amber_lenses(model, &hosts),
        false => vec![None; hosts.len()],
    };
    hosts
        .iter()
        .zip(lenses)
        .map(|(host, lens)| {
            let (at, half) = lens.unwrap_or_else(|| {
                let outward = Vec3::new(0.0, OUTWARD * host.at.y.signum(), 0.0);
                (host.at + outward, FALLBACK_HALF)
            });
            Indicator {
                at,
                direction: host.direction,
                left: host.at.y > 0.0,
                half,
                flags: host.flags,
                lens: lens.is_some(),
            }
        })
        .collect()
}

#[derive(Clone, Copy)]
struct Patch {
    area: f32,
    sum: Vec3,
    low: Vec3,
    high: Vec3,
}

impl Patch {
    const EMPTY: Self =
        Self { area: 0.0, sum: Vec3::ZERO, low: Vec3::splat(f32::INFINITY), high: Vec3::splat(f32::NEG_INFINITY) };

    fn add(&mut self, at: Vec3, area: f32) {
        self.area += area;
        self.sum += at * area;
        self.low = self.low.min(at);
        self.high = self.high.max(at);
    }

    fn lens(&self) -> Option<(Vec3, Vec2)> {
        let span = self.high - self.low;
        if self.area < LEAST_AREA || span.max_element() > MOST_EXTENT {
            return None;
        }
        let half = Vec2::new(span.y * 0.5, span.z * 0.5).clamp(Vec2::splat(0.03), Vec2::new(0.14, 0.10));
        Some((self.sum / self.area, half))
    }
}

/// The amber patch beside each host, on the host's side of the car.
fn amber_lenses(model: &CarModel, hosts: &[&Lamp]) -> Vec<Option<(Vec3, Vec2)>> {
    let mut patches = vec![Patch::EMPTY; hosts.len()];
    let mut decoded: HashMap<u32, Option<Vec<u8>>> = HashMap::new();
    for placement in &model.placements {
        let Some(solid) = model.solids.get(&placement.solid) else { continue };
        for group in &solid.groups {
            let Some(hash) = group.diffuse_texture(solid) else { continue };
            let art = model.textures.get(&model.swaps.resolve(hash)).or_else(|| model.textures.get(&hash));
            let Some(art) = art else { continue };
            let start = group.first_index as usize;
            let Some(indices) = solid.indices.get(start..start + group.num_indices as usize) else { continue };
            for tri in indices.as_chunks::<3>().0 {
                let vertex = |i: u16| solid.vertices.get(group.base_vertex as usize + usize::from(i));
                let [Some(a), Some(b), Some(c)] = tri.map(vertex) else { continue };
                let corners = [a, b, c].map(|v| place(placement.transform, v.position));
                if !hosts.iter().any(|host| near(host, corners)) {
                    continue;
                }
                let pixels = decoded.entry(hash).or_insert_with(|| blackbox_tpk::decode_rgba8(art));
                let Some(pixels) = pixels else { continue };
                let uv = [a, b, c].map(|v| Vec2::from_array(v.uv));
                samples(corners, uv, |at, uv, area| {
                    let (w, h) = (art.width as usize, art.height as usize);
                    let x = ((uv.x.rem_euclid(1.0) * w as f32) as usize).min(w - 1);
                    let y = ((uv.y.rem_euclid(1.0) * h as f32) as usize).min(h - 1);
                    if !pixels.get((y * w + x) * 4..).and_then(|p| p.get(..4)).is_some_and(is_amber) {
                        return;
                    }
                    for (host, patch) in hosts.iter().zip(&mut patches) {
                        if at.y * host.at.y > 0.0 && ((at - host.at).abs() / SEARCH).length_squared() < 1.0 {
                            patch.add(at, area);
                        }
                    }
                });
            }
        }
    }
    patches.iter().map(Patch::lens).collect()
}

fn place(transform: Mat4, position: [f32; 3]) -> Vec3 {
    transform.transform_point3(Vec3::from_array(position))
}

/// Whether the box round a triangle comes within reach of the lamp.
fn near(host: &Lamp, corners: [Vec3; 3]) -> bool {
    let [a, b, c] = corners;
    let (low, high) = (a.min(b).min(c), a.max(b).max(c));
    (low - SEARCH).cmple(host.at).all() && (high + SEARCH).cmpge(host.at).all()
}

/// Visits points spread over a triangle, each with its texture coordinate and its share of the area.
fn samples(corners: [Vec3; 3], uv: [Vec2; 3], mut visit: impl FnMut(Vec3, Vec2, f32)) {
    let [a, b, c] = corners;
    let area = (b - a).cross(c - a).length() * 0.5;
    if !area.is_finite() || area <= 0.0 {
        return;
    }
    let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
    let steps = ((longest / SAMPLE).ceil() as usize).clamp(1, MOST_SAMPLES);
    let share = area / (steps * (steps + 1) / 2) as f32;
    for i in 0..steps {
        for j in 0..steps - i {
            let (u, v) = ((i as f32 + 1.0 / 3.0) / steps as f32, (j as f32 + 1.0 / 3.0) / steps as f32);
            let w = 1.0 - u - v;
            visit(a * w + b * u + c * v, uv[0] * w + uv[1] * u + uv[2] * v, share);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amber_is_told_from_red_clear_and_grey() {
        assert!(is_amber(&[230, 120, 20, 255]));
        assert!(is_amber(&[150, 80, 10, 255]));
        for other in [[200, 20, 20, 255], [240, 240, 235, 255], [120, 118, 110, 255], [240, 200, 20, 255]] {
            assert!(!is_amber(&other), "{other:?}");
        }
    }

    #[test]
    fn the_samples_cover_the_area_of_a_triangle() {
        let mut total = 0.0;
        let corners = [Vec3::ZERO, Vec3::new(0.2, 0.0, 0.0), Vec3::new(0.0, 0.1, 0.0)];
        samples(corners, [Vec2::ZERO; 3], |at, _, area| {
            assert!(at.min_element() >= 0.0);
            total += area;
        });
        assert!((total - 0.01).abs() < 1e-5, "{total}");
    }

    #[test]
    fn a_patch_as_large_as_a_body_panel_is_not_a_lens() {
        let mut patch = Patch::EMPTY;
        patch.add(Vec3::new(2.0, 0.7, 0.6), 0.002);
        patch.add(Vec3::new(2.0, 0.8, 0.6), 0.002);
        assert!(patch.lens().is_some_and(|(at, _)| (at.y - 0.75).abs() < 1e-5));
        patch.add(Vec3::new(1.4, 0.8, 0.6), 0.01);
        assert_eq!(patch.lens(), None);
    }

    #[test]
    #[ignore = "requires installed car models"]
    fn installed_traffic_has_an_indicator_at_every_corner() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("install")).unwrap();
        for name in
            ["TRAF4DSEDA", "TRAF4DSEDB", "TRAFHA", "TRAFSUVA", "TRAFTAXI", "TRAFVANB", "TRAFDMPTR", "COPMIDSIZE"]
        {
            let options = nfsmw_data::car::LoadOptions { lod: 'A', all_parts: false, preset: None };
            let Ok(model) = nfsmw_data::car::load_driving(&dir, name, &options) else { continue };
            let lamps = crate::scenes::world::car_lights::CarLights::for_model(&model);
            let found = lamps.indicators();
            for (left, front) in [(true, true), (true, false), (false, true), (false, false)] {
                assert!(found.iter().any(|i| i.left == left && (i.at.x > 0.0) == front), "{name}: {found:?}");
            }
            eprintln!("{name}: {:?}", found.iter().map(|i| (i.at, i.half, i.lens)).collect::<Vec<_>>());
        }
    }
}
