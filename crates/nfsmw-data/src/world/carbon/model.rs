//! Making Carbon's models this game's: the effect numbers, the order of the vertex colours and what they are for.

use std::ops::Range;

use blackbox_solid::Solid;

use super::cards;
use super::part::Part;

/// Carbon's effects this game has no counterpart of by number, drawn as plain world surfaces: 4 and 5 are its signs
/// and their backs, 25 lit windows and 26 water. 0, 1 and 3 mean the same in both games.
const PLAIN_EFFECTS: [u32; 4] = [SIGN_EFFECT, 5, WINDOW_EFFECT, WATER_EFFECT];
const SIGN_EFFECT: u32 = 4;
const WINDOW_EFFECT: u32 = 25;
const WATER_EFFECT: u32 = 26;
/// Set in a shading group's flags (which this game's world never reads) where Carbon draws a lit window, a sign or a card of
/// light: those glow at night. No group of this game has it.
pub const GLOWS_AT_NIGHT: u32 = 1 << 30;
/// The effects of the roads, the ground and the walls.
const LIT_EFFECTS: [u32; 2] = [1, 3];
/// Carbon's water has the waves in the vertex colours; this one stands in for them.
const WATER_COLOR: [u8; 4] = [64, 58, 52, 255];
/// A tangent for the few vertices whose stored one is not a number.
const ANY_TANGENT: [f32; 4] = [1.0, 0.0, 0.0, 1.0];

/// How much of a vertex colour's tint stays. Carbon is always night and has the light of its lamps in the colours.
const TINT: f32 = 0.5;
/// The same in the canyon, whose colours are the orange of a sunset.
const CANYON_TINT: f32 = 0.15;
/// Above this the lamps' light is taken back to [`GLOW`] of its strength, on the surfaces of [`LIT_EFFECTS`].
const KNEE: f32 = 72.0;
const GLOW: f32 = 0.35;

/// The least light of the ground in the canyon and where the light that is there takes over. Its cliffs are black where Carbon's
/// road never comes near by day.
const LEAST: f32 = 20.0;
const LIFTED: f32 = 44.0;

pub fn adapt(solid: &mut Solid, part: Part) {
    let tint = match part {
        Part::City => TINT,
        Part::Canyon => CANYON_TINT,
    };
    for index in 0..solid.vertex_buffers.len() {
        let effect = solid.groups.iter().find(|g| g.vertex_buffer as usize == index).map_or(0, |g| g.effect_id);
        let buffer = &solid.vertex_buffers[index];
        let first = buffer.first_vertex as usize;
        let vertices = first..first + buffer.vertex_count as usize;
        recolor(solid, vertices.clone(), effect, tint);
        if part == Part::Canyon && LIT_EFFECTS.contains(&effect) {
            solid.vertices[vertices].iter_mut().for_each(|vertex| vertex.color_bgra = lifted(vertex.color_bgra));
        }
    }
    for group in &mut solid.groups {
        if [SIGN_EFFECT, WINDOW_EFFECT].contains(&group.effect_id) {
            group.flags |= GLOWS_AT_NIGHT;
        }
        if PLAIN_EFFECTS.contains(&group.effect_id) {
            group.effect_id = 0;
        }
    }
    cards::adapt(solid);
    let broken = |t: &&mut [f32; 4]| t.iter().any(|v| !v.is_finite());
    solid.tangents.iter_mut().flatten().filter(broken).for_each(|t| *t = ANY_TANGENT);
}

fn recolor(solid: &mut Solid, vertices: Range<usize>, effect: u32, tint: f32) {
    let lit = LIT_EFFECTS.contains(&effect);
    for vertex in &mut solid.vertices[vertices] {
        vertex.color_bgra = match effect {
            WATER_EFFECT => WATER_COLOR,
            _ => day_color(vertex.color_bgra, lit, tint),
        };
    }
}

/// A stored colour (R, G, B, A) as this game's (B, G, R, A), without the strongest of the lamps' light.
fn day_color([r, g, b, a]: [u8; 4], lit: bool, tint: f32) -> [u8; 4] {
    let rgb = [r, g, b].map(f32::from);
    let grey = 0.3 * rgb[0] + 0.59 * rgb[1] + 0.11 * rgb[2];
    let scale = match lit && grey > KNEE {
        true => (KNEE + (grey - KNEE) * GLOW) / grey,
        false => 1.0,
    };
    let [r, g, b] = rgb.map(|v| ((grey + (v - grey) * tint) * scale).round().clamp(0.0, 255.0) as u8);
    [b, g, r, a]
}

/// A colour of the canyon with what is nearly black made as light as the shade of a day.
fn lifted([b, g, r, a]: [u8; 4]) -> [u8; 4] {
    let rgb = [b, g, r].map(f32::from);
    let light = rgb.into_iter().fold(0.0, f32::max);
    if light >= LIFTED {
        return [b, g, r, a];
    }
    let more = (LEAST + light * (1.0 - LEAST / LIFTED)) - light;
    let [b, g, r] = rgb.map(|v| (v + more).round() as u8);
    [b, g, r, a]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_canyon_is_nowhere_black() {
        assert_eq!(lifted([0, 0, 0, 9]), [20, 20, 20, 9]);
        assert_eq!(lifted([44, 40, 36, 255]), [44, 40, 36, 255]);
        let [b, g, r, _] = lifted([22, 20, 18, 255]);
        assert_eq!([b, g, r], [32, 30, 28]);
    }

    #[test]
    fn colours_change_order_and_lose_the_lamps() {
        assert_eq!(day_color([40, 40, 40, 7], true, TINT), [40, 40, 40, 7]);
        let [b, g, r, a] = day_color([230, 180, 120, 160], true, TINT);
        assert!(b < g && g < r && r < 140 && a == 160, "{b} {g} {r} {a}");
        assert_eq!(day_color([200, 200, 200, 255], false, TINT), [200, 200, 200, 255]);
    }
}
