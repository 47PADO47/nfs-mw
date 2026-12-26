//! Replace just the picture inside an authored button when its current binding
//! cannot be represented by that picture. Keep the package's position, opacity,
//! caption and click target.
use std::sync::LazyLock;

use super::{
    Bindings, Footer, InputDevice, KEY_ART, NodeKind, PAD_ART, Prompt, UiTree, button_root, buttons, has_ancestor,
    prompts,
};
use crate::frontend::prompts::{Frame, keycap, prompt_width};
use crate::ui::UiAssets;

pub(in crate::frontend) fn update(
    tree: &mut UiTree,
    name: &str,
    footer: Footer,
    bindings: &Bindings,
    device: InputDevice,
    assets: &UiAssets,
) {
    static DEFAULTS: LazyLock<Bindings> = LazyLock::new(Bindings::default);
    let Some(buttons) = buttons(name, footer) else { return };
    for button in buttons {
        let prompt = prompts::for_action(bindings, button.action, device);
        let Prompt::Key(ref text) = prompt else { continue };
        let group = match device {
            InputDevice::Keyboard => {
                if prompt == prompts::for_action(&DEFAULTS, button.action, device) {
                    continue;
                }
                button.keys
            }
            InputDevice::Xbox => button.pad,
        };
        let Some(root) = button_root(tree, group) else { continue };
        let Some(index) = tree.draw_order.iter().copied().find(|&i| {
            let node = &tree.nodes[i];
            matches!(node.kind, NodeKind::Image { texture, .. }
                if (device == InputDevice::Xbox && PAD_ART.contains(&texture)) || KEY_ART.contains(&texture))
                && node.visible
                && has_ancestor(tree, i, root)
        }) else {
            continue;
        };
        let art = &tree.nodes[index];
        let width = prompt_width(&prompt, assets);
        let horizontal = art.world.x_axis.truncate().length();
        let vertical = art.world.y_axis.truncate().length();
        let fit = (horizontal / width).min(vertical / 22.0).min(1.0);
        if !fit.is_finite() || fit <= 0.0 {
            continue;
        }
        let world = glam::Mat4::from_translation(art.world.w_axis.truncate());
        let frame = Frame::new(&tree.nodes[root], world, horizontal, vertical, true);
        tree.nodes[index].visible = false;
        tree.draw_order.retain(|&i| i != index);
        let first = tree.nodes.len();
        keycap(tree, text, -width * fit * 0.5, width * fit, fit, [255; 4], assets);
        frame.apply(tree, first);
    }
}
