//! Fusing the vignette into the colour treatment's composite: run as one draw, they cost one full-screen pass less.
//!
//! The passes stay in the chain under their own names (so the settings, `names()` and the tests see the same
//! list); only the encoding of a frame skips the absorbed passes.

use super::PostPass;

/// With a neutral screen mask, the two full-size images between treatment, vignette and mask
/// have no other reader. Round both intermediate colours in the composite just as the FP16 targets
/// do. Keep the separate pipelines warm for an active mask and leave the other chains alone.
pub(super) fn fuse_edges(
    chain: &mut Vec<&mut dyn PostPass>,
    ctx: &super::PassContext<'_>,
    enabled: bool,
    strength: f32,
) {
    let eligible = enabled
        && !ctx.warming
        && !ctx.secondary_view
        && !ctx.frame_generation
        && ctx.scene.color_format == wgpu::TextureFormat::Rgba16Float
        && strength > 0.0;
    for i in 0..chain.len() {
        let combine = eligible
            && chain.get(i + 1).is_some_and(|p| p.name() == "vignette")
            && chain.get(i + 2).is_some_and(|p| p.idle_mask());
        let intensity = match combine {
            true => strength,
            false => 0.0,
        };
        if chain[i].absorb_vignette(intensity) && combine {
            chain.drain(i + 1..i + 3);
            return;
        }
    }
}
