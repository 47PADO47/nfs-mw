//! A composed layer on its way in or out: the same nodes, fainter and a little aside.
//!
//! A theme that draws its pages from lists and the clock has nothing left to draw a page with once it is closed. What it
//! drew last is a finished tree, so the page leaves as that tree (`frontend/screens/leaving.rs`), and so does the HUD
//! (`hud/passage.rs`).

use blackbox_ui::{UiNode, UiTree};

/// A node at least this wide, canvas units, covers the window: it fades where it is, as moving it would bare an edge.
const WHOLE: f32 = 600.0;

/// The part of `tree` that `kept` lets through, with `opacity` of its strength and `shift` canvas units to the right.
pub fn faded(tree: &UiTree, opacity: f32, shift: f32, kept: impl Fn(&UiNode) -> bool) -> UiTree {
    let share = opacity.clamp(0.0, 1.0);
    let mut nodes = tree.nodes.clone();
    for node in &mut nodes {
        node.world_colour[3] = (f32::from(node.world_colour[3]) * share).round() as u8;
        if node.world.x_axis.truncate().length() < WHOLE {
            node.world.w_axis.x += shift;
        }
    }
    let draw_order = tree.draw_order.iter().copied().filter(|&i| kept(&tree.nodes[i])).collect();
    UiTree { nodes, draw_order }
}

#[cfg(test)]
mod tests {
    use glam::{Mat4, Vec3};

    use super::*;

    fn node(width: f32, name_hash: u32) -> UiNode {
        let world = Mat4::from_translation(Vec3::new(10.0, 0.0, 0.0)) * Mat4::from_scale(Vec3::new(width, 10.0, 1.0));
        UiNode { world, name_hash, world_colour: [255, 255, 255, 200], ..UiNode::default() }
    }

    #[test]
    fn a_layer_fades_whole_and_moves_but_for_what_covers_the_window() {
        let tree = UiTree { nodes: vec![node(100.0, 0), node(700.0, 0)], draw_order: vec![1, 0] };
        let out = faded(&tree, 0.5, -8.0, |_| true);
        assert!(out.nodes.iter().all(|node| node.world_colour == [255, 255, 255, 100]));
        assert_eq!([out.nodes[0].world.w_axis.x, out.nodes[1].world.w_axis.x], [2.0, 10.0]);
        assert_eq!(out.draw_order, [1, 0], "as it was drawn");
    }

    #[test]
    fn what_is_not_kept_is_not_drawn() {
        let tree = UiTree { nodes: vec![node(100.0, 7), node(100.0, 0)], draw_order: vec![0, 1] };
        assert_eq!(faded(&tree, 1.0, 0.0, |node| node.name_hash != 7).draw_order, [1]);
    }
}
