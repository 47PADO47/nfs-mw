//! Strings of the Windows and the bundled fonts, drawn as pictures.

use blackbox_feng::UiNode;
use blackbox_ui::justify;
use glam::Vec3;

use super::raster_cache::{raster_size, snapped};
use super::{BlackboxPresenter, MeshBuilder, send, vertex_colour};
use crate::gui::UiOutput;
use crate::ui::raster_text::{self, UNITS_ASPECT, UNITS_PER_SCALE};

impl BlackboxPresenter {
    /// Draws `text` in the Windows font: the string is rasterised once and drawn as a texture, centred in the node's box
    /// and leaning by `RASTER_ITALIC`. The box keeps the string's proportions, so the text is never stretched.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn raster_text(
        &mut self,
        pixels_per_point: f32,
        node: &UiNode,
        text: &str,
        font_key: u32,
        justification: u32,
        lean_fraction: f32,
        out: &mut UiOutput,
        builder: &mut MeshBuilder,
        scale: f32,
        origin: [f32; 2],
    ) {
        let _trace = blackbox_trace::scope("HUD: text raster / cache");
        // Each font key has its own look (the Remastered text is wider and heavier than the Custom text), so the keys keep
        // apart in the cache.
        let Some(face) = raster_text::face(font_key) else { return };
        // The node's scale is the text's size: its height in canvas units is the scale times `UNITS_PER_SCALE`.
        // Its origin is the centre of the text, as the layout places it.
        let height = node.world.y_axis.y * UNITS_PER_SCALE;
        if height <= 0.0 {
            return;
        }
        // A face rasterised at its drawn size keeps a picture per size; the others keep one, scaled when it is drawn.
        let size = match face.sized() {
            true => raster_size(height * scale * pixels_per_point),
            false => 0,
        };
        let (id, aspect) = match self.raster.get(text, (font_key, size)) {
            Some(entry) => entry,
            None if !self.pace.admits() => return,
            None => {
                let rendered = match size {
                    0 => raster_text::render(text, face),
                    px => raster_text::render_at(text, face, px as f32),
                };
                let Some(image) = rendered else { return };
                let aspect = image.width as f32 / image.height as f32;
                let id = self.raster.insert(text, (font_key, size), aspect, &mut out.freed);
                send(id, image, out);
                (id, aspect)
            }
        };
        let width = height * aspect * UNITS_ASPECT;
        // The node's point is the text's left, centre or right edge, as its justification says, so the text is drawn
        // from that edge.
        let shift = if justification & justify::H_RIGHT != 0 {
            -width / 2.0
        } else if justification & justify::H_CENTRE != 0 {
            0.0
        } else {
            width / 2.0
        };
        let centre = node.world.w_axis;
        // A face drawn at its raster size lands on whole pixels, so its stems are not smeared over two.
        let placed = |at: f32, half: f32, origin: f32| match face.sized() {
            true => snapped(at, half, (scale, pixels_per_point, origin)),
            false => at,
        };
        let cx = placed(centre.x + shift, width / 2.0, origin[0]);
        let cy = placed(centre.y, height / 2.0, origin[1]);
        let lean = lean_fraction * height / 2.0;
        let corners = [
            Vec3::new(cx - width / 2.0 + lean, cy - height / 2.0, 0.0),
            Vec3::new(cx + width / 2.0 + lean, cy - height / 2.0, 0.0),
            Vec3::new(cx + width / 2.0 - lean, cy + height / 2.0, 0.0),
            Vec3::new(cx - width / 2.0 - lean, cy + height / 2.0, 0.0),
        ];
        let uvs = [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]];
        builder.quad(id, corners, uvs, [vertex_colour(node.world_colour, false); 4], scale, origin);
    }
}
