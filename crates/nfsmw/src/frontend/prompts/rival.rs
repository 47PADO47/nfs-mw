//! Rival and reward actions use the bindings of the device currently driving the menu.

use super::{Footer, Hint, HintLabel as L, prompts, screen};
use crate::input::{Action, Bindings, InputDevice};

pub(super) fn hints(name: &str, footer: Footer, bindings: &Bindings, device: InputDevice) -> Option<Vec<Hint>> {
    use Action::{MenuAccept, MenuBack, MenuButton2, MenuDown, MenuLeft, MenuRight, MenuUp};
    let action = |a, label| (vec![prompts::for_action(bindings, a, device)], label, Some(a));
    let select = |a, b| (prompts::pair(bindings, a, b, device), L::Select, None);
    let challenge = L::Game(0x3bf2_cf8c);
    match footer {
        Footer::RivalReady => {
            Some(vec![action(MenuBack, L::Back), action(MenuAccept, L::Accept), action(MenuButton2, challenge)])
        }
        Footer::RivalResult => Some(vec![action(MenuAccept, L::Continue)]),
        Footer::RewardCards { shown: false, .. } => Some(Vec::new()),
        Footer::RewardCards { vertical, complete, .. } => {
            if complete {
                return Some(vec![action(MenuAccept, L::Continue)]);
            }
            let navigation = match vertical {
                true => select(MenuUp, MenuDown),
                false => select(MenuLeft, MenuRight),
            };
            Some(vec![navigation, action(MenuAccept, L::Accept)])
        }
        Footer::Standard if name.eq_ignore_ascii_case(screen::SAFE_HOUSE_RIVAL_CHALLENGE) => {
            Some(vec![select(MenuUp, MenuDown), action(MenuAccept, L::ViewRival), action(MenuBack, L::Back)])
        }
        _ => None,
    }
}

pub(super) fn hide_legacy(tree: &mut blackbox_feng::UiTree, name: &str) {
    if name.eq_ignore_ascii_case(screen::SAFE_HOUSE_RIVAL_CHALLENGE) {
        super::legacy::hide_roots(tree, &[0x3a6d_7ce1, 0xcb58_1c3d, 0x80c0_0f4d]);
        super::legacy::hide_children(tree, 0x84bc_f2b5);
    }
    if name.eq_ignore_ascii_case(screen::SAFEHOUSE_MARKERS) {
        super::legacy::hide_roots(tree, &[0x1e61_7436]);
        super::legacy::hide_children(tree, 0x84bc_f2b5);
    }
}

/// Put the active binding on the overview's challenge button. Keep the footer action on
/// layouts without that button, including the list-based themes.
pub(super) fn challenge_key(
    tree: &mut blackbox_feng::UiTree,
    bindings: &Bindings,
    device: InputDevice,
    assets: &crate::ui::UiAssets,
) -> bool {
    use crate::ui::prompts::Prompt;
    use glam::{Mat4, Vec3};
    let Some(root) = tree.nodes.iter().find(|n| n.name_hash == 0x55f6_aa1a && n.visible) else { return false };
    let key = prompts::for_action(bindings, Action::MenuButton2, device);
    let width = super::prompt_width(&key, assets);
    let frame =
        super::Frame::new(root, root.world * Mat4::from_translation(Vec3::new(-11.0, -9.0, 20.0)), width, 26.0, true);
    super::legacy::hide_roots(tree, &[0x68a2_9a8b, 0x7a8b_6bd0]);
    let first = tree.nodes.len();
    match key {
        Prompt::Icon(glyph) => super::image(tree, glyph, 0.0, 0.0, 25.0),
        Prompt::Key(label) => super::keycap(tree, &label, -width * 0.5, width, 1.0, [255; 4], assets),
    }
    frame.apply(tree, first);
    true
}
