//! The night lights of the city besides its lamps: traffic signals, signs and shop windows, placed in the world. They
//! have slots of their own, because a shop beside the car matters more than a street lamp at the end of the road.
use super::selection;
use super::storefront::Fronts;
use crate::scenes::world::resident::Placed;
use blackbox_gfx::{InstanceKey, LocalLight, MeshHandle};
use glam::Vec3;
use std::sync::Arc;

/// Lights further away than this are not on.
pub(super) const REACH: f32 = 150.0;
/// The share of the light limit they may take, one in this many.
const SHARE: usize = 3;
/// The signals that light the road, and how far their colour carries on wet asphalt.
const SIGNALS: usize = 14;
const SIGNAL_RANGE: f32 = 55.0;
const HIDDEN: u32 = 0x10;

/// A placed model that gives off light, in the world.
#[derive(Clone, Debug)]
pub(in crate::scenes::world) struct FrontPlace {
    pub place: u32,
    /// Around its lights.
    middle: Vec3,
    radius: f32,
    lights: Vec<LocalLight>,
    /// Emission of its sign panels at full night.
    pub panel: Option<f32>,
}

/// A number from 0 to 1 that stays with a place in the world.
pub(super) fn chance(at: Vec3) -> f32 {
    let [x, y, z] = (at * 4.0).round().to_array().map(|v| v as i32 as u32);
    let mut h = x.wrapping_mul(0x9E37_79B1) ^ y.wrapping_mul(0x85EB_CA77) ^ z.wrapping_mul(0xC2B2_AE3D);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    (h >> 8) as f32 / (u32::MAX >> 8) as f32
}

/// The condition of a sign: a few are broken, and the rest are not equally bright.
fn condition(at: Vec3) -> f32 {
    let chance = chance(at);
    if chance < 0.08 { 0.0 } else { 0.62 + 0.38 * chance }
}

impl FrontPlace {
    pub(in crate::scenes::world) fn index(
        placed: &[Placed],
        fronts: impl Fn(MeshHandle) -> Option<Arc<Fronts>>,
    ) -> Vec<Self> {
        let mut index = Vec::new();
        for (place, p) in placed.iter().enumerate().filter(|(_, p)| p.flags & HIDDEN == 0) {
            let Some(found) = p.lods.iter().flatten().find_map(|&mesh| fronts(mesh)) else { continue };
            let Ok(place) = u32::try_from(place) else { break };
            index.extend(Self::placed(place, p, &found));
        }
        index
    }

    fn placed(place: u32, p: &Placed, fronts: &Fronts) -> Option<Self> {
        let state = condition(p.transform.w_axis.truncate() + p.transform.transform_vector3(Vec3::ONE));
        let light = |front: &super::storefront::Front| {
            let lamps = match front.room {
                Some(room) => room.lamps(p.transform)?,
                None => Vec3::splat(state),
            };
            let light = LocalLight {
                position: p.transform.transform_point3(front.position).to_array(),
                direction: p.transform.transform_vector3(front.direction).normalize_or(Vec3::NEG_Z).to_array(),
                range: front.range,
                outer_cos: 0.06,
                inner_cos: 0.76,
                color: (front.colour * lamps).to_array(),
                upper_plane: None,
                casts_shadow: false,
                shadow_exclude: None,
            };
            (light.valid() && front.colour.max_element() * lamps.max_element() > 0.02).then_some(light)
        };
        let lights: Vec<_> = fronts.lights.iter().filter_map(light).collect();
        let at = |light: &LocalLight| Vec3::from_array(light.position);
        let middle = lights.iter().map(at).sum::<Vec3>() / lights.len().max(1) as f32;
        let radius = lights.iter().map(|light| at(light).distance(middle)).fold(0.0, f32::max);
        let panel = fronts.panel.map(|power| power * state);
        (panel.is_some() || !lights.is_empty()).then_some(Self { place, middle, radius, lights, panel })
    }

    /// Adds its lights within reach of `camera`.
    pub(super) fn push(&self, camera: Vec3, out: &mut Vec<(f32, InstanceKey, LocalLight)>, key: InstanceKey) {
        if self.lights.is_empty() || self.middle.distance(camera) > REACH + self.radius {
            return;
        }
        let near = self.lights.iter().map(|light| (Vec3::from_array(light.position).distance(camera), key, *light));
        out.extend(near.filter(|(distance, ..)| *distance < REACH));
    }
}

/// A lit traffic signal: where its lens is, where it faces, its colour, and how much of it the camera sees.
pub(in crate::scenes::world) struct Signal {
    pub at: Vec3,
    pub forward: Vec3,
    pub colour: Vec3,
    pub seen: f32,
}

/// The nearest `signals` as lights, faded where the next one would come in.
pub(super) fn signals(mut signals: Vec<Signal>, camera: Vec3, strength: f32, out: &mut Vec<LocalLight>) {
    signals.sort_by(|a, b| a.at.distance_squared(camera).total_cmp(&b.at.distance_squared(camera)));
    let boundary = signals.get(SIGNALS).map_or(REACH, |s| s.at.distance(camera).min(REACH));
    out.extend(signals.iter().take(SIGNALS).filter_map(|signal| {
        let level = strength * signal.seen * selection::fade(boundary, signal.at.distance(camera));
        (level > 0.005).then(|| LocalLight {
            position: (signal.at + signal.forward * 0.4).to_array(),
            direction: (signal.forward - Vec3::Z * 0.12).normalize_or(Vec3::NEG_Z).to_array(),
            range: SIGNAL_RANGE,
            // The hood keeps it off the ground below, so nobody drives through a coloured flood.
            outer_cos: 0.78,
            inner_cos: 0.975,
            color: (signal.colour * level).to_array(),
            upper_plane: None,
            casts_shadow: false,
            shadow_exclude: None,
        })
    }));
}

/// Keeps the nearest of `near` that fit beside the signals already in `out`, faded towards the first left out.
pub(super) fn choose(
    near: &mut [(f32, InstanceKey, LocalLight)],
    limit: u32,
    strength: f32,
    out: &mut Vec<LocalLight>,
) {
    near.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let room = (limit as usize / SHARE).saturating_sub(out.len());
    let boundary = near.get(room).map_or(REACH, |(distance, ..)| *distance);
    out.extend(near.iter().take(room).map(|(distance, _, light)| {
        let level = strength * selection::fade(boundary, *distance);
        LocalLight { color: light.color.map(|c| c * level), ..*light }
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lamp(x: f32) -> (f32, InstanceKey, LocalLight) {
        let light = LocalLight {
            position: [x, 0.0, 3.0],
            range: 16.0,
            direction: [0.0, 0.0, -1.0],
            outer_cos: 0.1,
            color: [1.0; 3],
            inner_cos: 0.8,
            upper_plane: None,
            casts_shadow: false,
            shadow_exclude: None,
        };
        (x, InstanceKey::new(1, x as u32), light)
    }

    #[test]
    fn the_nearest_lights_take_a_third_and_the_last_ones_fade() {
        let mut near: Vec<_> = (0..90).rev().map(|i| lamp(i as f32)).collect();
        let mut out = Vec::new();
        choose(&mut near, 192, 1.0, &mut out);
        assert_eq!(out.len(), 64);
        assert_eq!(out[0].color, [1.0; 3]);
        assert!(out[63].color[0] < 0.01, "nothing pops when the next light takes the slot");
        assert!(out.windows(2).all(|pair| pair[0].color[0] >= pair[1].color[0]));
    }

    #[test]
    fn a_few_signs_are_dark_and_none_is_too_bright() {
        let states: Vec<f32> = (0..2000).map(|i| condition(Vec3::new(i as f32 * 7.3, i as f32 * 3.1, 4.0))).collect();
        let dark = states.iter().filter(|state| **state == 0.0).count();
        assert!((80..260).contains(&dark), "{dark}");
        assert!(states.iter().all(|state| *state == 0.0 || (0.62..=1.0).contains(state)));
    }
}
