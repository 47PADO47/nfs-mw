//! Rear emitters on the fitted car. Only enhanced trails use this cache.
use super::{CarLights, CarModel, Kind, Lamp, Vec3};
use glam::Vec3Swizzles;

const FALLBACK: Vec3 = Vec3::new(0.0, 0.20, 0.11);

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Aperture {
    marker: Vec3,
    face: Option<f32>,
    centre: Vec3,
    share: f32,
    ribbon_share: f32,
    size: Vec3,
}

pub(super) fn collect(model: &CarModel, lamps: &[Lamp]) -> Vec<Aperture> {
    let mut lenses: Vec<_> = lamps
        .iter()
        .filter(|l| l.kind == Kind::Tail)
        .map(|lamp| Aperture {
            marker: lamp.at,
            face: None,
            centre: lamp.at,
            share: 1.0,
            ribbon_share: 1.0,
            size: FALLBACK,
        })
        .collect();
    if lenses.is_empty() || model.driving_lods.traffic {
        return Vec::new();
    }
    let mut spans = vec![(Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY)); lenses.len()];
    for p in &model.placements {
        let Some(solid) = model.solids.get(&p.solid) else { continue };
        let lamp = solid.name.contains("BRAKELIGHT");
        // Some cars have the glass in the body itself. A kit can also cover the original lens.
        if !lamp
            && !solid.name.contains("_BODY_")
            && !solid.name.contains("_REAR_BUMPER_")
            && !solid.name.contains("_DAMAGE0_REAR")
        {
            continue;
        }
        let points: Vec<_> =
            solid.vertices.iter().map(|v| p.transform.transform_point3(Vec3::from_array(v.position))).collect();
        if lamp {
            for (lens, (min, max)) in lenses.iter().zip(&mut spans) {
                for &at in &points {
                    if at.distance_squared(lens.marker) <= 0.55 * 0.55 {
                        *min = min.min(at);
                        *max = max.max(at);
                    }
                }
            }
        }
        for group in &solid.groups {
            let start = group.first_index as usize;
            let Some(indices) = solid.indices.get(start..start + group.num_indices as usize) else { continue };
            for tri in indices.as_chunks::<3>().0 {
                let [Some(&a), Some(&b), Some(&c)] =
                    tri.map(|i| points.get(group.base_vertex as usize + usize::from(i)))
                else {
                    continue;
                };
                let low = a.min(b).min(c);
                let high = a.max(b).max(c);
                for lens in &mut lenses {
                    let at = lens.marker;
                    if at.x + 0.08 < low.x
                        || at.x - 0.20 > high.x
                        || !at.yz().cmpge(low.yz()).all()
                        || !at.yz().cmple(high.yz()).all()
                    {
                        continue;
                    }
                    if let Some(x) = intersection(at, a, b, c) {
                        lens.face = Some(lens.face.map_or(x, |old| old.min(x)));
                    }
                }
            }
        }
    }
    for (i, (min, max)) in spans.into_iter().enumerate() {
        let span = max - min;
        if span.y > 0.03 && span.z > 0.02 {
            lenses[i].size = Vec3::new(0.0, span.y.clamp(0.08, 0.4), span.z.clamp(0.06, 0.25));
        }
    }
    group_lenses(&mut lenses);
    lenses
}

impl Aperture {
    fn origin(&self) -> Vec3 {
        let x = self.face.map_or(self.marker.x - 0.04, |face| face - 0.006);
        Vec3::new(x, self.marker.y, self.marker.z)
    }
}

// Adjacent bulbs in a single housing feed one streak. Keep widely separated lamps distinct,
// and split the available light between the markers on each side.
fn group_lenses(lenses: &mut [Aperture]) {
    lenses.sort_by(|a, b| a.marker.y.total_cmp(&b.marker.y));
    for side in lenses.chunk_by_mut(|a, b| a.marker.y.signum() == b.marker.y.signum()) {
        let share = 1.0 / side.len() as f32;
        for group in side.chunk_by_mut(|a, b| a.marker.distance_squared(b.marker) < 0.15 * 0.15) {
            let mut centre = group.iter().map(Aperture::origin).sum::<Vec3>() / group.len() as f32;
            // Put the shared edge just outside the most protruding bulb.
            centre.x = group.iter().map(|l| l.origin().x).fold(centre.x, f32::min);
            let mut ribbon_share = share * group.len() as f32;
            for lens in group {
                lens.centre = centre;
                lens.share = share;
                lens.ribbon_share = ribbon_share;
                ribbon_share = 0.0;
            }
        }
    }
}

// Project along the car's longitudinal axis. Both windings occur on mirrored parts.
fn intersection(at: Vec3, a: Vec3, b: Vec3, c: Vec3) -> Option<f32> {
    let (u, v, p) = (b - a, c - a, at - a);
    let area = u.yz().perp_dot(v.yz());
    if area.abs() < 1e-9 {
        return None;
    }
    let s = p.yz().perp_dot(v.yz()) / area;
    let t = u.yz().perp_dot(p.yz()) / area;
    if s < -1e-5 || t < -1e-5 || s + t > 1.00001 {
        return None;
    }
    let x = a.x + s * u.x + t * v.x;
    ((-0.20..=0.08).contains(&(x - at.x))).then_some(x)
}

impl CarLights {
    fn lens(&self, at: Vec3) -> Option<&Aperture> {
        self.apertures.iter().find(|lens| lens.marker.distance_squared(at) < 1e-6)
    }

    pub fn aperture(&self, at: Vec3) -> Vec3 {
        self.lens(at).map_or(FALLBACK, |lens| lens.size)
    }

    pub fn trail_source(&self, lamp: &Lamp) -> (Vec3, Vec3, f32, f32) {
        let Some(lens) = self.lens(lamp.at) else {
            let origin = lamp.at + lamp.direction.normalize_or_zero() * 0.04;
            return (origin, origin, 1.0, 1.0);
        };
        (lens.origin(), lens.centre, lens.share, lens.ribbon_share)
    }
}
