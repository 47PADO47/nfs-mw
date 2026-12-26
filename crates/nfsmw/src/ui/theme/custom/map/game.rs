//! The game's own minimap in the round face: the original's map tiles, its icons and the player's arrow, as the Original look
//! shows them. Nothing is drawn or coloured here. The HUD places the package's objects every frame whatever the look is
//! (`hud/minimap.rs`, `hud/blips.rs`), with the original's rules for what shows, its turn, its fade and its place on the
//! rim; this only moves them from the original's round window ([`MapFace`]) into the face, all at one scale.

use blackbox_ui::{Component, DrawList, LayoutCx, NodeKind, Rect, UiNode};
use glam::{Mat4, Vec2};

use super::place::Area;
use crate::hud::{HudState, MAP_WINDOW, MapFace, MapPicture, roots};
use crate::ui::theme::custom::tokens::fade;
use crate::ui::theme::original::{FengSubtree, FrameCell};

/// The depth of the icons, over the ring as in the original, and what a unit of the package's own depth (1 to 99 for them)
/// counts: they keep their order.
const ICON_Z: f32 = 55.0;
const DEPTH: f32 = 0.005;

/// The way from the original's window to the face.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Move {
    from: Vec2,
    to: Vec2,
    scale: f32,
}

impl Move {
    fn of(face: &MapFace, area: &Area) -> Self {
        let window = (MAP_WINDOW * face.unit).max(f32::EPSILON);
        Self { from: face.centre, to: area.centre, scale: area.half.x / window }
    }

    fn matrix(self) -> Mat4 {
        let scale = Mat4::from_scale(Vec2::splat(self.scale).extend(1.0));
        Mat4::from_translation(self.to.extend(0.0)) * scale * Mat4::from_translation(-self.from.extend(0.0))
    }
}

/// Some of the package's objects, moved into the face.
struct Moved {
    objects: FengSubtree,
    way: Mat4,
    alpha: f32,
}

impl Component for Moved {
    /// The objects are laid out where the HUD placed them.
    fn layout(&mut self, _cx: &LayoutCx<'_>, _bounds: Rect) {}

    fn build(&self, out: &mut DrawList) {
        let mut own = DrawList::new();
        self.objects.build(&mut own);
        for node in own.iter().filter(|node| node.visible && !matches!(node.kind, NodeKind::Group)) {
            out.push(UiNode {
                world: self.way * node.world,
                position: self.way.transform_point3(node.position),
                z: ICON_Z + node.z * DEPTH,
                colour: fade(node.colour, self.alpha),
                world_colour: fade(node.world_colour, self.alpha),
                // The links are positions in the list of the subtree alone.
                parent: None,
                ..node.clone()
            });
        }
    }
}

/// Pushes the icons and the player's arrow of `frame`'s HUD tree into `area` at `alpha`.
pub fn icons(frame: &FrameCell, face: &MapFace, (area, alpha): (&Area, f32), out: &mut Vec<Box<dyn Component>>) {
    let way = Move::of(face, area).matrix();
    for roots in [roots::blips(), roots::minimap_arrow()] {
        out.push(Box::new(Moved { objects: FengSubtree::hud(frame, roots), way, alpha }));
    }
}

/// Whether `picture` is the running race's own, which has the race's route on it.
pub fn has_route(picture: &MapPicture, hud: &HudState) -> bool {
    hud.map_source.event().is_some_and(|event| nfsmw_data::minimap::event_stem(event) == picture.stem())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_windows_middle_and_rim_go_to_the_faces() {
        let way = Move { from: Vec2::new(-341.0, 139.0), to: Vec2::new(-300.0, 170.0), scale: 53.2 / 63.0 }.matrix();
        let at = |x: f32, y: f32| way.transform_point3(glam::Vec3::new(x, y, 20.0));
        assert!((at(-341.0, 139.0) - glam::Vec3::new(-300.0, 170.0, 20.0)).length() < 1e-3);
        assert!((at(-341.0 + 63.0, 139.0).x - (-300.0 + 53.2)).abs() < 1e-3, "the rim is the rim");
    }
}
