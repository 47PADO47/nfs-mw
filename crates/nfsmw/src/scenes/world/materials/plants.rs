//! Plants that the original draws with its ordinary scenery effect; see `docs/specs/world-material-routing.md`.

use blackbox_gfx::Shading;
use blackbox_hash::bstring_hash;
use blackbox_solid::Solid;

/// The plant textures that ordinary scenery groups use. Everything else in the pack that shows leaves has the tree effect.
const PLANTS: [u32; 17] = [
    bstring_hash("ORG_BUSHG_AL"),
    bstring_hash("ORG_BUSHRED_A_LL"),
    bstring_hash("ORG_BUSH_B_AL"),
    bstring_hash("ORG_BUSH_D_AL"),
    bstring_hash("ORG_BUSH_E_AL"),
    bstring_hash("ORG_BUSH_H_JG"),
    bstring_hash("ORG_CT_BUSH1"),
    bstring_hash("ORG_CT_FLOWERPURPLE"),
    bstring_hash("ORG_CT_HEDGELP"),
    bstring_hash("ORG_CT_JUNIPER_A"),
    0xd591_8ce4, // ORG_CT_PALMFRONDTOPBUSH...: the packs store only the first 23 characters of the name
    bstring_hash("ORG_CT_PLANTERPALMBUSH"),
    bstring_hash("ORG_CT_TREELINE1"),
    bstring_hash("ORG_CT_TREELINE_FIR_512"),
    bstring_hash("ORG_FERNS_JG"),
    bstring_hash("ORG_IVY_A_CK"),
    bstring_hash("ORG_SCRUBBRUSH_B"),
];

/// Give the plants among a solid's ordinary scenery groups the world material that the enhanced skylight lights as
/// leaves. Without that skylight it draws exactly like [`Shading::World`]. Groups that have a material keep it.
pub(in crate::scenes::world) fn route(solid: &Solid, materials: &mut [Option<Shading>]) {
    for (material, group) in materials.iter_mut().zip(&solid.groups) {
        let plant = group.diffuse_texture(solid).is_some_and(|texture| PLANTS.contains(&texture));
        if group.effect_id == 0 && material.is_none() && plant {
            *material = Some(Shading::WorldFoliage);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plant_names_give_the_identifiers_of_the_texture_packs() {
        for hash in [0x6334_4935, 0xd654_17bf, 0x8b8f_e06f, 0x6c79_45ea, 0xb5b5_9739, 0x1e11_c12b, 0xd591_8ce4] {
            assert!(PLANTS.contains(&hash), "{hash:#010x}");
        }
    }
}
