//! Replacement hints inherit a package's animated footer, before its legacy hints are hidden.

use blackbox_feng::{UiNode, UiTree};
use glam::{Mat4, Vec3};

use super::ids::screen;
use super::logic::Footer;

/// The group of `Quick_Race_Brief.fng` that holds the Back and Accept hints, which the footer replaces.
pub const BRIEF_FOOTER: u32 = 0x03CA_06E1;
/// The group of `Quick_Race_Brief.fng` that holds the Randomize hint, which the footer replaces.
pub const BRIEF_RANDOMIZE: u32 = 0x02DD_F58C;
/// The footer buttons of `PostRace_Pursuit.fng`, which the drawn hints replace: the console Continue and Pursuit groups
/// (game flag `0x40`, which the PC game hides when a package loads) and the PC Continue and Infractions groups (flag 8).
/// The console Continue group owns the footer's fade.
pub const PURSUIT_FOOTERS: [u32; 4] = [0x05D8_5A9F, 0x6BF6_5436, 0x9502_D148, 0x3FC7_2F9D];

pub struct Frame {
    pub world: Mat4,
    pub width: f32,
    pub height: f32,
    pub centred: bool,
    parent: usize,
    opacity: u8,
    visible: bool,
}

impl Frame {
    pub fn find(tree: &UiTree, name: &str, footer: Footer, assets: &crate::ui::UiAssets) -> Option<Self> {
        if matches!(footer, Footer::WorldMap { .. }) {
            let root = tree.nodes.iter().find(|node| node.guid == 0xF9622)?;
            let world = root.world * Mat4::from_translation(Vec3::new(0.0, 204.0, 0.0));
            return Some(Self::new(root, world, 580.0, 25.0, true));
        }
        if let Some(frame) = super::prompts::sheets::frame(tree, name) {
            return Some(frame);
        }
        if let Some(frame) = super::prompts::race::frame(tree, name) {
            return Some(frame);
        }
        if let Some(frame) = super::prompts::sms::frame(tree, footer) {
            return Some(frame);
        }
        if footer == Footer::GarageTuningHelp {
            let root = tree.nodes.iter().find(|n| n.name_hash == 0x64bc_dff2)?;
            return Some(Self::new(root, root.world, 140.0, 26.0, false));
        }
        if name.eq_ignore_ascii_case(screen::SAFE_HOUSE_RIVAL_BIO) {
            let root = tree.nodes.iter().find(|n| n.name_hash == 0xdde3_db34)?;
            let bar = tree.nodes.iter().find(|n| n.name_hash == 0xc6d9_1a27 && is_inside(tree, n, root.index))?;
            let at = root.world.inverse().transform_point3(bar.world.w_axis.truncate());
            let world = root.world * Mat4::from_translation(at.truncate().extend(0.0));
            return Some(Self::new(root, world, bar.size.x.abs(), bar.size.y.abs(), false));
        }
        if name.eq_ignore_ascii_case(screen::CONTROLS) {
            let root = tree.nodes.iter().find(|n| n.name_hash == 0x1b67_88be)?;
            let world = root.world * Mat4::from_translation(Vec3::new(0.0, 215.0, 0.0));
            return Some(Self::new(root, world, 548.0, 26.0, false));
        }
        // The garage's Add New Car page is the car select package, whose footer group sits at the screen's centre with its bar
        // far below: it takes the bar's place as the custom race's car select does.
        if footer.is_garage() && !name.eq_ignore_ascii_case(screen::CAR_SELECT) {
            let main = name.eq_ignore_ascii_case("CustomizeMain.fng")
                || name.to_ascii_lowercase().starts_with("customizecategory");
            let groups = match main {
                true => [0x17b1_f254, 0x84bc_f2b5, 0xb3a6_9e89, 0xc0a3_2823],
                false => [0x84bc_f2b5, 0xb3a6_9e89, 0x17b1_f254, 0xc0a3_2823],
            };
            let root = groups
                .into_iter()
                .find_map(|hash| tree.nodes.iter().find(|node| node.name_hash == hash && node.world.w_axis.z > 0.0))?;
            let at = Vec3::new(0.0, root.world.w_axis.y, root.world.w_axis.z);
            let mut left = -295.0_f32;
            let mut right = 295.0_f32;
            if matches!(footer, Footer::GarageCategories { .. }) {
                if let Some((x, y0, y1)) = caption_left(tree, assets)
                    && y1 >= at.y - 13.0
                    && y0 <= at.y + 13.0
                {
                    right = right.min(x - 8.0);
                }
                left = left.min(right);
            }
            let world = Mat4::from_translation(Vec3::new((left + right) * 0.5, at.y, at.z));
            return Some(Self::new(root, world, right - left, 26.0, false));
        }
        if [screen::SPLASH, screen::SPLASH_WIDE].iter().any(|s| name.eq_ignore_ascii_case(s)) {
            let n = tree.nodes.iter().find(|n| n.name_hash == 0xC4DF_3FF2)?;
            return Some(Self::new(n, n.world, 220.0, 32.0, true));
        }
        // These groups own the footer fade; the image supplies its rectangle, not its low background alpha.
        let (group, background) = match name.to_ascii_lowercase().as_str() {
            "pause_main.fng" => (0x2FE7_4244, 0x81B4_FAD0),
            "pause_options.fng" | "pause_pc_controller.fng" | "postrace_milestonerewards.fng" | "sms_mailboxes.fng" => {
                (0xB3A6_9E89, 0x81B4_FAD0)
            }
            "ingamereputationoverview.fng"
            | "ingameracesheet.fng"
            | "ingamemilestones.fng"
            | "ingamebounty.fng"
            | "ingamerivalchallenge.fng" => (0xB3A6_9E89, 0x81B4_FAD0),
            "options.fng" | "ea_trax_jukebox.fng" | "challengeseries.fng" => (0x84BC_F2B5, 0x3D3B_C1AC),
            "safehouserivalchallenge.fng"
            | "safehousemarkers.fng"
            | "safehousereputationoverview.fng"
            | "safehouseracesheet.fng"
            | "safehousemilestones.fng"
            | "safehousebounty.fng" => (0x84BC_F2B5, 0x3D3B_C1AC),
            // The custom race's screens (`custom_race/`); the career's car lot keeps the package's own footer.
            "track_select.fng" | "track_options.fng" | "showcase.fng" => (0x84BC_F2B5, 0x3D3B_C1AC),
            "car_select.fng"
                if footer.is_custom_car_select()
                    || footer.is_garage()
                    || matches!(footer, Footer::CareerCarSelect { .. }) =>
            {
                (0x84BC_F2B5, 0x3D3B_C1AC)
            }
            "mainmenu.fng" | "mainmenu_sub.fng" | "mc_profilemanager.fng" => (0x17B1_F254, 0xC6AF_DD7E),
            // The profile list's footer group is empty and sits below its panel: the hints go where its Back button was,
            // inside the panel's footer.
            "mc_list.fng" => {
                let root = tree.nodes.iter().find(|n| n.name_hash == super::ids::QUIT_BUTTON)?;
                return Some(Self::new(root, root.world, 150.0, 26.0, false));
            }
            // The Quick Play brief's footer has no bar of its own to centre on: Back and Accept share one group and
            // Randomize has another, none with a box a click can hit. The hints go on the Back group's line, centred.
            "quick_race_brief.fng" => {
                let root = tree.nodes.iter().find(|n| n.name_hash == BRIEF_FOOTER)?;
                let at = Vec3::new(0.0, root.world.w_axis.y, root.world.w_axis.z);
                return Some(Self::new(root, Mat4::from_translation(at), 540.0, 26.0, true));
            }
            // The pursuit result's bar is a top-level image outside any group: the hints take its rectangle, at the
            // depth of the Continue group whose fade they follow.
            "postrace_pursuit.fng" => {
                let root = tree.nodes.iter().find(|n| n.name_hash == PURSUIT_FOOTERS[0])?;
                let bar = tree.nodes.iter().find(|n| n.name_hash == 0x81B4_FAD0)?;
                let at = Vec3::new(bar.world.w_axis.x, bar.world.w_axis.y, root.world.w_axis.z);
                let (width, height) = (bar.size.x.abs() - 12.0, bar.size.y.abs());
                return Some(Self::new(root, Mat4::from_translation(at), width, height, false));
            }
            _ => return None,
        };
        let root = tree.nodes.iter().find(|n| n.name_hash == group)?;
        let bar = tree.nodes.iter().find(|n| n.name_hash == background && is_inside(tree, n, root.index))?;
        // Where the bar's origin is in the group's space: its own offset for a child, the sum of the offsets for a deeper one.
        let at = root.world.inverse().transform_point3(bar.world.w_axis.truncate());
        let world = root.world * Mat4::from_translation(at.truncate().extend(0.0));
        Some(Self::new(root, world, bar.size.x.abs() - 12.0, bar.size.y.abs(), false))
    }

    pub(super) fn new(root: &UiNode, world: Mat4, width: f32, height: f32, centred: bool) -> Self {
        Self { world, width, height, centred, parent: root.index, opacity: root.world_colour[3], visible: root.visible }
    }

    pub(super) fn faded(mut self, alpha: u8) -> Self {
        self.opacity = (u16::from(self.opacity) * u16::from(alpha) / 255) as u8;
        self
    }

    /// The pad's Back group sits just below Accept in Pause_Main. Keep the package spacing
    /// independent of the width available for the replacement captions.
    pub(super) fn pause_back_offset(&self, tree: &UiTree) -> f32 {
        let y = |hash| {
            tree.nodes.iter().find(|n| n.parent == Some(self.parent) && n.name_hash == hash).map(|n| n.local_position.y)
        };
        match (y(0x812A_09D4), y(0x6A21_8478)) {
            (Some(back), Some(accept)) => back - accept,
            _ => 0.0,
        }
    }

    pub fn apply(&self, tree: &mut UiTree, first: usize) {
        for n in &mut tree.nodes[first..] {
            n.parent = Some(self.parent);
            n.world = self.world * n.world;
            n.position = n.world.transform_point3(Vec3::ZERO);
            n.z = n.position.z;
            n.world_colour[3] = (u16::from(n.world_colour[3]) * u16::from(self.opacity) / 255) as u8;
            n.visible = self.visible && n.world_colour[3] != 0 && n.z > 0.0;
        }
        tree.draw_order.retain(|i| *i < first || tree.nodes[*i].visible);
    }
}

/// Whether `node` is `root` or inside it, following the parents.
fn is_inside(tree: &UiTree, node: &UiNode, root: usize) -> bool {
    let mut parent = node.parent;
    for _ in 0..tree.nodes.len() {
        match parent {
            Some(p) if p == root => return true,
            Some(p) => parent = tree.nodes.get(p).and_then(|n| n.parent),
            None => return false,
        }
    }
    false
}

/// Actual caption glyph bounds reserve space without guessing its current text length.
pub(super) fn caption_left(tree: &UiTree, assets: &crate::ui::UiAssets) -> Option<(f32, f32, f32)> {
    let node = tree.nodes.iter().find(|n| n.name_hash == super::ids::ICON_TITLE && n.visible)?;
    let blackbox_feng::NodeKind::Text { font, justification, leading, max_width } = node.kind else { return None };
    let font = assets.font(font)?;
    let size = assets.texture_size(assets.resolve(font.texture_hash))?;
    let layout = font.layout_scaled(
        node.text.as_deref()?,
        blackbox_feng::font::TextStyle { justification, leading, max_width },
        size,
        assets.font_scale(font.hash),
    );
    let squeeze = match max_width > 0 && justification & 0x10 == 0 && layout.width > max_width as f32 {
        true => max_width as f32 / layout.width,
        false => 1.0,
    };
    let mut bounds = (f32::INFINITY, f32::INFINITY, f32::NEG_INFINITY);
    for q in layout.quads {
        for (x, y) in [(q.x0, q.y0), (q.x1, q.y1)] {
            let p = node.world.transform_point3(Vec3::new(x * squeeze, y, 0.0));
            bounds.0 = bounds.0.min(p.x);
            bounds.1 = bounds.1.min(p.y);
            bounds.2 = bounds.2.max(p.y);
        }
    }
    bounds.0.is_finite().then_some(bounds)
}
