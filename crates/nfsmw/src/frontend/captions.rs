//! Installed equal-depth string pairs that need their shadow submitted first.
//! Keep unrelated text and the package's colours and geometry intact.
use blackbox_feng::UiTree;

use super::ids::screen;

pub(super) fn challenge_text(tree: &mut UiTree, name: &str) {
    if name.eq_ignore_ascii_case(screen::SAFE_HOUSE_REPUTATION_OVERVIEW) {
        order_caption(tree, 0x000F_64E5, 0x000F_B428);
    } else if name.eq_ignore_ascii_case(screen::IN_GAME_REPUTATION_OVERVIEW) {
        order_caption(tree, 0x000F_C3DE, 0x000F_C3DF);
    }
}

/// The two strings have identical depth. Their one-pixel offset is the shadow.
pub(super) fn order_caption(tree: &mut UiTree, caption: u32, shadow: u32) {
    let position = |guid| tree.draw_order.iter().position(|&i| tree.nodes[i].guid == guid);
    if let (Some(face), Some(offset)) = (position(caption), position(shadow))
        && face < offset
        && tree.nodes[tree.draw_order[face]].z == tree.nodes[tree.draw_order[offset]].z
    {
        tree.draw_order.swap(face, offset);
    }
}
