//! The three safe-house panels use PAD_BUTTON5 for the authored Tips overlay.

use blackbox_feng::UiTree;
use glam::{Mat4, Vec3};

use super::{Action, Bindings, Footer, Frame, Hint, HintLabel as L, InputDevice, legacy, prompts, screen};
use crate::frontend::career_screens::rep_sheets::Kind;

pub(in crate::frontend) const TIPS: u32 = 0x61df_9966;

fn has_help(name: &str) -> bool {
    [screen::SAFE_HOUSE_RACE_SHEET, screen::SAFE_HOUSE_MILESTONES, screen::SAFE_HOUSE_BOUNTY]
        .iter()
        .any(|s| name.eq_ignore_ascii_case(s))
}

fn is_help(name: &str) -> bool {
    ["SafehouseRaceSheet_HELP.fng", "SafehouseMilestones_HELP.fng", "SafeHouseBounty_HELP.fng"]
        .iter()
        .any(|s| name.eq_ignore_ascii_case(s))
}

pub(in crate::frontend) fn covered(sheet: &str, top: &str) -> bool {
    has_help(sheet) && is_help(top)
}

pub(in crate::frontend) fn cover(tree: &mut UiTree) {
    legacy::hide_roots(tree, &[0x84bc_f2b5, 0xc0a3_2823, 0xc0a6_849b, 0x12fd_7d4a]);
}

pub(super) fn hints(name: &str, footer: Footer, bindings: &Bindings, device: InputDevice) -> Option<Vec<Hint>> {
    use Action::{MenuAccept, MenuBack, MenuButton1, MenuDown, MenuUp};
    let action = |a, label| (vec![prompts::for_action(bindings, a, device)], label, Some(a));
    if is_help(name) {
        return Some(vec![action(MenuBack, L::Back)]);
    }
    Kind::of(&name.to_ascii_lowercase())?;
    let tips = has_help(name);
    let mut hints = vec![action(MenuBack, L::Back)];
    if device == InputDevice::Keyboard || !tips {
        hints.push((prompts::pair(bindings, MenuUp, MenuDown, device), L::Select, None));
    }
    if footer == Footer::BackAccept {
        hints.push(action(MenuAccept, L::Accept));
    }
    if tips {
        hints.push(action(MenuButton1, L::Game(TIPS)));
    }
    Some(hints)
}

pub(in crate::frontend) fn frame(tree: &UiTree, name: &str) -> Option<Frame> {
    if !is_help(name) {
        return None;
    }
    let panel = tree.nodes.iter().find(|n| n.name_hash == 0x0df0_3d06)?;
    let world = Mat4::from_translation(Vec3::new(0.0, 215.0, 101.0));
    Some(Frame::new(panel, world, 554.0, 26.0, false))
}

pub(super) fn hide_legacy(tree: &mut UiTree, name: &str) {
    if is_help(name) {
        legacy::hide_roots(tree, &[0xc0a3_2823, 0xd7a4_bd15]);
    }
}
