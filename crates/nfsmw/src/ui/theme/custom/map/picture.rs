//! The map's drawing on the overlay: the game's own map tiles, redrawn in the look (`hud/map_ink`), turned and scaled with
//! the view.
//!
//! - **On the panel** every tile in view is one quad, cut to the panel's shape by the presenter (`UiNode::clip`), so the
//!   map ends sharp on the panel's edge at every angle.
//! - **On the screen** the map fades towards its edge. A tile is drawn as [`BLOCKS`] by [`BLOCKS`] blocks, each tinted at
//!   its four corners by the fade there, so the edge is smooth.

use blackbox_ui::{Clip, Component, DrawList, Leaning, NodeKind, UiNode};
use glam::{Mat4, Vec2, Vec3, Vec4};

use super::draw::Stage;
use crate::hud::MapPicture;
use crate::ui::theme::custom::tokens::fade;

/// Blocks per tile side where the edge is soft. A tile is 832 m in the city map, so a block is 104 m.
pub const BLOCKS: i32 = 8;

/// The picture's quads as one component, so a frame boxes one part.
struct Quads(Vec<UiNode>);

impl Component for Quads {
    /// Each quad is laid out where it is made.
    fn layout(&mut self, _cx: &blackbox_ui::LayoutCx<'_>, _bounds: blackbox_ui::Rect) {}

    fn build(&self, out: &mut DrawList) {
        out.reserve(self.0.len());
        for quad in &self.0 {
            out.push(quad.clone());
        }
    }
}

/// The picture in the stage's view, in `tint` (its alpha is the picture's opacity) at depth `z`. `None` where the car is
/// off it.
pub fn picture_part(picture: &MapPicture, stage: &Stage<'_>, (tint, z): ([u8; 4], f32)) -> Option<Box<dyn Component>> {
    let quads = match stage.clip {
        Clip::Leaning(shape) => on_panel(picture, stage, shape, (tint, z)),
        _ => on_screen(picture, stage, (tint, z)),
    };
    (!quads.is_empty()).then(|| Box::new(Quads(quads)) as Box<dyn Component>)
}

/// The tiles in view, cut to `shape`.
fn on_panel(picture: &MapPicture, stage: &Stage<'_>, shape: Leaning, (tint, z): ([u8; 4], f32)) -> Vec<UiNode> {
    let grid = Grid::new(picture, stage, 1);
    let quad = |(c, r)| Some(grid.quad(c, r, picture.tile(c, r)?, z));
    grid.in_view().filter_map(quad).map(|node| UiNode { clip: Some(shape), ..tinted(node, [tint; 4]) }).collect()
}

/// The blocks in view, each fading with the stage's edge.
fn on_screen(picture: &MapPicture, stage: &Stage<'_>, (tint, z): ([u8; 4], f32)) -> Vec<UiNode> {
    let grid = Grid::new(picture, stage, BLOCKS);
    let mut quads = Vec::new();
    for (c, r) in grid.in_view() {
        let Some(key) = picture.tile(c / BLOCKS, r / BLOCKS) else { continue };
        let corners = grid.corners(c, r).map(|at| fade(tint, stage.clip.fade(at, stage.band)));
        if corners.iter().all(|corner| corner[3] == 0) {
            continue;
        }
        quads.push(tinted(grid.quad(c, r, key, z), corners));
    }
    quads
}

fn tinted(node: UiNode, corners: [[u8; 4]; 4]) -> UiNode {
    UiNode { colour: corners[0], world_colour: corners[0], corner_colours: Some(corners), ..node }
}

/// The picture cut into equal squares, `cut` of them along a tile's side, in one frame's view.
struct Grid<'a> {
    stage: &'a Stage<'a>,
    /// The world place of the picture's top left, and a square's side in metres.
    corner: [f32; 2],
    metres: f32,
    cut: i32,
    /// Squares along the picture's side.
    across: i32,
}

impl<'a> Grid<'a> {
    fn new(picture: &MapPicture, stage: &'a Stage<'a>, cut: i32) -> Self {
        let calibration = picture.calibration();
        let across = cut * picture.tiles_per_side();
        let corner = [calibration.origin[0], calibration.origin[1] + calibration.width];
        Self { stage, corner, metres: calibration.width / across as f32, cut, across }
    }

    /// The columns and rows, from the picture's top left, of the squares under the circle round the car that holds the
    /// map.
    fn in_view(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (car, reach) = (self.stage.view.car, self.stage.reach / self.stage.view.scale);
        let last = self.across - 1;
        let place = |metres: f32| (metres / self.metres).floor() as i32;
        let (left, down) = (car[0] - self.corner[0], self.corner[1] - car[1]);
        let columns = place(left - reach).max(0)..=place(left + reach).min(last);
        let rows = place(down - reach).max(0)..=place(down + reach).min(last);
        rows.flat_map(move |r| columns.clone().map(move |c| (c, r)))
    }

    /// The canvas place `(x, y)` squares right of and below the picture's top left.
    fn at(&self, x: f32, y: f32) -> Vec2 {
        self.stage.view.to_screen([self.corner[0] + x * self.metres, self.corner[1] - y * self.metres])
    }

    /// The canvas corners of the square, clockwise from its top left on the picture.
    fn corners(&self, c: i32, r: i32) -> [Vec2; 4] {
        [(0, 0), (1, 0), (1, 1), (0, 1)].map(|(x, y)| self.at((c + x) as f32, (r + y) as f32))
    }

    /// The square in column `c` and row `r`, showing its part of the texture `texture`.
    fn quad(&self, c: i32, r: i32, texture: u32, z: f32) -> UiNode {
        let [origin, right, _, below] = self.corners(c, r);
        let middle = self.at(c as f32 + 0.5, r as f32 + 0.5);
        let axis = |v: Vec2| Vec4::new(v.x, v.y, 0.0, 0.0);
        let world = Mat4::from_cols(
            axis(right - origin),
            axis(below - origin),
            Vec4::Z,
            Vec3::new(middle.x, middle.y, z).extend(1.0),
        );
        let part = |n: i32| (n % self.cut) as f32 / self.cut as f32;
        let side = 1.0 / self.cut as f32;
        let uv = [part(c), part(r), part(c) + side, part(r) + side];
        let whole = [0.0, 0.0, 1.0, 1.0];
        UiNode {
            kind: NodeKind::Image { texture, uv, mask: None, mask_rotation: [0.5, 0.5, 0.0], mask_uv: whole },
            world,
            z,
            visible: true,
            ..UiNode::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use blackbox_minimap::Calibration;
    use blackbox_ui::Rect;

    use super::super::view::MapView;
    use super::*;

    fn picture() -> MapPicture {
        MapPicture::new("MINI_MAP", Calibration { origin: [0.0, 0.0], width: 800.0 })
    }

    fn stage(view: &MapView, clip: Clip) -> Stage<'_> {
        Stage { view, clip, lines: clip, band: 10.0, route_band: 0.0, inner: clip, reach: 60.0, scale: 1.0 }
    }

    /// The canvas place of a corner of the unit quad.
    fn corner(node: &UiNode, x: f32, y: f32) -> Vec2 {
        let at = node.world * Vec4::new(x, y, 0.0, 1.0);
        Vec2::new(at.x, at.y)
    }

    #[test]
    fn a_tile_lies_where_the_world_puts_it_and_turns_with_the_view() {
        // The car is on the corner four tiles meet in; a tile is 100 m, half a unit to the metre.
        // Heading east, the picture's north is to the left: its top left goes to the bottom left.
        for (heading, expected) in [([0.0, 1.0], Vec2::new(-50.0, -50.0)), ([1.0, 0.0], Vec2::new(-50.0, 50.0))] {
            let view = MapView::new([400.0, 400.0], heading, true, 0.5, Vec2::ZERO);
            let stage = stage(&view, Clip::None);
            let picture = picture();
            let grid = Grid::new(&picture, &stage, 1);
            let node = grid.quad(3, 3, 1, 0.0);
            assert!(corner(&node, 0.5, 0.5).length() < 1e-3, "its bottom right is the car");
            assert!((corner(&node, -0.5, -0.5) - expected).length() < 1e-3, "{heading:?}");
        }
    }

    #[test]
    fn the_panel_takes_whole_tiles_cut_to_its_shape() {
        let view = MapView::new([400.0, 400.0], [0.0, 1.0], true, 0.5, Vec2::ZERO);
        let shape = Leaning::new(Rect::new(0.0, 0.0, 80.0, 60.0), 0.2);
        let quads = on_panel(&picture(), &stage(&view, Clip::Leaning(shape)), shape, ([255; 4], 3.0));
        assert_eq!(quads.len(), 16, "120 m each way from the car: four tiles a side");
        assert!(quads.iter().all(|quad| quad.clip == Some(shape) && quad.z == 3.0));
    }

    #[test]
    fn on_the_screen_a_block_fades_corner_by_corner() {
        let view = MapView::new([400.0, 400.0], [0.0, 1.0], true, 0.5, Vec2::ZERO);
        let field = Clip::Rect(Rect::new(0.0, 0.0, 80.0, 60.0));
        let quads = on_screen(&picture(), &stage(&view, field), ([255; 4], 3.0));
        let alphas = |quad: &UiNode| quad.corner_colours.expect("a tint per corner").map(|corner| corner[3]);
        assert!(quads.iter().any(|quad| alphas(quad) == [255; 4]), "the middle is whole");
        assert!(quads.iter().any(|quad| alphas(quad).contains(&0)), "and the edge goes to nothing");
        assert!(quads.iter().all(|quad| alphas(quad) != [0; 4]), "nothing is drawn past it");
    }
}
