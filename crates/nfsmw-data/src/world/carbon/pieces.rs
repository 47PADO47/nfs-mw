//! The pieces a prop of Carbon's breaks into. Its lists of parts leave many of them unmarked where this game marks every
//! piece of a whole model as internal, so they would be drawn over the whole one.

use blackbox_scenery::ModelHierarchy;

/// Marks a part this game draws only on its own, not with its parent.
const INTERNAL: u8 = 1;

/// Keeps the pieces of a prop with a whole model for when it breaks.
pub fn hide(mut parts: ModelHierarchy) -> ModelHierarchy {
    if parts.nodes.first().is_some_and(|whole| whole.model_hash != 0) {
        for piece in &mut parts.nodes[1..] {
            piece.flags |= INTERNAL;
        }
    }
    parts
}

#[cfg(test)]
mod tests {
    use blackbox_scenery::ModelNode;

    use super::*;

    fn prop(whole: u32) -> ModelHierarchy {
        let node = |model_hash, child_count| ModelNode {
            name_hash: model_hash,
            model_hash,
            flags: 0,
            parent: 0,
            child_count,
            first_child: 1,
        };
        ModelHierarchy { name_hash: 1, nodes: vec![node(whole, 2), node(8, 0), node(9, 0)] }
    }

    #[test]
    fn a_whole_prop_is_drawn_without_its_pieces() {
        let parts = hide(prop(7));
        assert_eq!(parts.visible_nodes(0), [0]);
        assert_eq!(parts.visible_nodes(2), [2]);
    }

    #[test]
    fn a_prop_of_nothing_but_parts_shows_them() {
        assert_eq!(hide(prop(0)).visible_nodes(0), [0, 1, 2]);
    }
}
