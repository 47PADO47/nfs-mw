//! The see-through cards Carbon paints its light with (`docs/specs/carbon-props.md`): beams, flares and lit windows. Its city
//! is always dark, so they are always drawn there; here the beams make way for real lights and the rest belongs to the night.

use std::collections::HashSet;

use blackbox_hash::bstring_hash;
use blackbox_solid::{ShadingGroup, Solid};
use glam::Vec3;

use super::model::GLOWS_AT_NIGHT;

/// A beam of 1.2 km over a casino, on the texture of the flares.
const CASINO_BEAM: &str = "XBU_MAYANLIGHT";
/// The beam of a flood or search light.
const BEAMS: [&str; 2] = ["OBJ_LIGHT_SEARCH_01_D", "PAN_SEARCHLIGHT_01_D"];
/// The halo of a lamp and the glow around a sign.
const FLARES: [&str; 14] = [
    "SFX_FLARE_LIGHT_01_D",
    "SFX_FLARE_LIGHT_02_D",
    "SFX_FLARE_SMALLBLUE_D",
    "SFX_FLARE_SMALLGREEN_D",
    "SFX_FLARE_SMALLRED_D",
    "SFX_FLARE_SMALLYELLOW_D",
    "SFX_FLARE_SMALLRED_ANIM001",
    "SFX_FLAREGREEN_ANIM001",
    "SFX_FLARE_TILEABLE_01_D",
    "SFX_FLARE_YELLOWBLINKING_01",
    "SFX_HWYSIGNSPOTLIGHTS_01_D",
    "SGN_CORPORATE_02GLOW_D",
    "SGN_MAZDA_GLOW_02_D",
    "BLINKINGLIGHTS_ANIM001",
];
/// The light behind windows, laid over the wall in the wall's own plane.
const WINDOWS: [&str; 11] = [
    "ARC_BRICK_REDOLDGUNGYWINLIT_02_D",
    "ARC_STOREFRONT_DOORWINLIT_02_D",
    "ARC_STUCCO_LITWINDOW_01_D",
    "ARC_WINDOWS_LIGHTED_01_D",
    "ARC_WINDOWS_LIGHTED_02_D",
    "ARC_WINDOWS_LIGHTED_03_D",
    "ARC_WINDOWS_LITUP_01_D",
    "ARC_WINDOWS_LITUP_02_D",
    "ARC_WINDOWS_LIT_04_D",
    "ARC_WINDOW_BLACKLIT_01_D",
    "SFX_LITWINDOW_A_01",
];
/// Neon laid over a wall the same way; it is lit by day as well.
const NEON: [&str; 4] =
    ["SFX_A_NEONROLLINGLINE_01_D", "SFX_A_NEONROLLING_01_D", "SFX_A_NEONROLLING_02_D", "SFX_NEONSCROLL_01_D"];
/// How far a layer is lifted off the wall it lies on, so that the two do not fight for the same pixels, metres.
const LIFT: f32 = 0.04;

/// Whether a texture is the halo of a lamp.
pub fn is_halo(texture: u32) -> bool {
    FLARES.iter().any(|name| name.starts_with("SFX_FLARE") && bstring_hash(name) == texture)
}

/// Leaves out the beams, marks the other cards as light of the night and lifts the layers off their
/// walls.
pub fn adapt(solid: &mut Solid) {
    let mut known = [Vec::new(), Vec::new(), Vec::new()];
    for (hashes, names) in known.iter_mut().zip([&BEAMS[..], &WINDOWS[..], &NEON[..]]) {
        hashes.extend(names.iter().map(|name| bstring_hash(name)));
    }
    let [beams, windows, neon] = known;
    let shows = |solid: &Solid, group: &ShadingGroup, textures: &[u32]| {
        group.diffuse_texture(solid).is_some_and(|texture| textures.contains(&texture))
    };
    let mut groups = std::mem::take(&mut solid.groups);
    let casino = solid.name.to_ascii_uppercase().starts_with(CASINO_BEAM);
    groups.retain(|group| !casino && !shows(solid, group, &beams));
    let night = [&FLARES.map(bstring_hash)[..], &windows].concat();
    for group in &mut groups {
        if shows(solid, group, &night) {
            group.flags |= GLOWS_AT_NIGHT;
        }
    }
    let layers = [windows, neon].concat();
    let is_layer: Vec<bool> = groups.iter().map(|group| shows(solid, group, &layers)).collect();
    solid.groups = groups;
    if is_layer.contains(&true) {
        lift(solid, &is_layer);
    }
}

/// Moves the corners of the marked groups out along their normals, but for those a wall shares.
fn lift(solid: &mut Solid, is_layer: &[bool]) {
    let mut corners = [HashSet::new(), HashSet::new()];
    for (group, &layer) in solid.groups.iter().zip(is_layer) {
        let range = group.first_index as usize..(group.first_index + group.num_indices) as usize;
        let indices = solid.indices.get(range).unwrap_or_default();
        corners[usize::from(layer)].extend(indices.iter().map(|&i| usize::from(i) + group.base_vertex as usize));
    }
    let [walls, layers] = corners;
    for &corner in layers.difference(&walls) {
        let Some(vertex) = solid.vertices.get_mut(corner) else { continue };
        let out = Vec3::from_array(vertex.normal).normalize_or_zero() * LIFT;
        vertex.position = (Vec3::from_array(vertex.position) + out).to_array();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::carbon::bridge::Bridge;

    /// A model of two groups with their own corners, the second on `texture`.
    fn model(name: &str, texture: &str) -> Solid {
        let mut solids = Bridge::build(1).unwrap().solids;
        let mut solid = solids.remove(solids.iter().position(|s| s.name.starts_with("CARBON_BRIDGE_BANK")).unwrap());
        solid.name = name.to_owned();
        solid.vertices.truncate(3);
        solid.vertices.extend_from_within(..);
        solid.indices = vec![0, 1, 2, 0, 1, 2];
        solid.texture_hashes = vec![bstring_hash("ARC_WALL"), bstring_hash(texture)];
        let mut wall = solid.groups[0].clone();
        (wall.first_index, wall.num_indices, wall.base_vertex) = (0, 3, 0);
        wall.texture_slots[0] = 0;
        let mut card = wall.clone();
        (card.first_index, card.base_vertex) = (3, 3);
        card.texture_slots[0] = 1;
        solid.groups = vec![wall, card];
        solid
    }

    #[test]
    fn a_beam_goes_and_a_flare_shows_at_night() {
        let mut flood = model("XOu_FloodBeamAmber_1b_00", BEAMS[0]);
        adapt(&mut flood);
        assert_eq!(flood.groups.len(), 1);
        assert_eq!(flood.groups[0].flags & GLOWS_AT_NIGHT, 0);
        let mut flare = model("XOu_FlareRadS_1b_00", FLARES[0]);
        adapt(&mut flare);
        assert_eq!(flare.groups.iter().map(|g| g.flags & GLOWS_AT_NIGHT != 0).collect::<Vec<_>>(), [false, true]);
        let mut casino = model("XBu_MayanLightA_1b_00", FLARES[0]);
        adapt(&mut casino);
        assert!(casino.groups.is_empty());
    }

    #[test]
    fn lit_windows_come_off_the_wall_they_lie_on() {
        let mut tower = model("XBu_FinancialTowerA_1b_00", WINDOWS[5]);
        adapt(&mut tower);
        let [wall, light] = [0, 3].map(|i| Vec3::from_array(tower.vertices[i].position));
        assert!(((light - wall).length() - LIFT).abs() < 1e-3);
        assert_ne!(tower.groups[1].flags & GLOWS_AT_NIGHT, 0);
    }

    #[test]
    fn a_corner_the_wall_shares_stays() {
        let mut tower = model("XBu_FinancialTowerA_1b_00", NEON[0]);
        tower.groups[1].base_vertex = 0;
        let before = tower.vertices.clone();
        adapt(&mut tower);
        assert_eq!(tower.vertices, before);
        assert_eq!(tower.groups[1].flags & GLOWS_AT_NIGHT, 0, "neon is lit by day");
    }
}
