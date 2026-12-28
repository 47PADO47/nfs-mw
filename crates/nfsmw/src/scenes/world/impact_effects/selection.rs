//! Split the selected PC group by texture. Wood dust and other non-spark
//! emitters keep their authored clock even when a sibling is enhanced.
use super::Link;
use blackbox_hash::bstring_hash;

pub(in crate::scenes::world) fn spark_texture(texture: u32) -> bool {
    const SPARKS: [u32; 6] = [
        bstring_hash("FX_SPARK01_ADDITIVE"),
        bstring_hash("FX_SPARK02_ADDITIVE"),
        bstring_hash("FX_SPARK03_ADDITIVE"),
        bstring_hash("FX_SPARK04_ADDITIVE"),
        bstring_hash("FX_SPARK05_ADDITIVE"),
        bstring_hash("FX_SPARK01_ADDITIVE_ANIM"),
    ];
    SPARKS.contains(&texture)
}

pub(super) fn take_sparks(selected: &mut Option<(Link, f32)>, distance: f32, hit: bool) -> bool {
    let Some((link, magnitude)) = selected.as_mut() else { return false };
    let visible = if hit { distance <= link.visual_cull } else { distance < link.visual_cull };
    let intensity = link.intensity(*magnitude);
    let Some(group) = link.particles.as_mut() else { return false };
    if !group.emitters.iter().flatten().any(|e| spark_texture(e.texture)) {
        return false;
    }
    let mut active = false;
    for slot in &mut group.emitters {
        let Some(e) = slot else { continue };
        if spark_texture(e.texture) {
            active |= (e.intensity[0]..=e.intensity[1]).contains(&intensity);
            *slot = None;
            continue;
        }
        if e.texture == bstring_hash("FX_GLOW01_ADDITIVE") {
            *slot = None;
        }
    }
    if group.emitters.iter().all(Option::is_none) {
        *selected = None;
    }
    visible && intensity > 0.0 && active
}
