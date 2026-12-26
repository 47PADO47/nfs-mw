//! The picture step (`blackbox_gfx::PictureGrade`, docs/colour-looks.md): the look of the player's choice and the brighter
//! nights, in one pass. Its place in the chain is [`AFTER`] and nothing else, so it can move by changing that list.

use super::display::Mapping;
use super::filter::{Blend, Draw, Filter, Params, filter_source};
use super::{PassContext, PassIo, PostChain, PostPass};
use blackbox_gfx::{PictureGrade, PictureLook};

/// The name the chain knows the pass by.
pub(super) const NAME: &str = "picture";
/// The passes it follows: everything that is still part of the scene's light. The tone mapping, the darker corners and the
/// edge smoothing come after it.
const AFTER: [&str; 3] = ["auto-exposure", "bloom", "scene treatment"];

pub(super) fn source() -> String {
    filter_source(include_str!("../../shaders/picture.wgsl"))
}

/// The parameter block. `night` is how far the world is into the night (0 to 1), `brightness` the pursuit look's flash.
pub(super) fn params(grade: PictureGrade, hdr: bool, night: f32, brightness: f32) -> Params {
    let grade = grade.sanitized();
    let look = match grade.look {
        PictureLook::None => 0.0,
        PictureLook::Natural => 1.0,
        PictureLook::Modern => 2.0,
        PictureLook::Film => 3.0,
    };
    let lift = match grade.brighter_nights {
        true => night.clamp(0.0, 1.0),
        false => 0.0,
    };
    // A look stands in for the colour treatment, which brings the flash itself.
    let brightness = match grade.keeps_highlights() {
        true => brightness,
        false => 1.0,
    };
    Params { a: [look, grade.strength, f32::from(hdr), lift], b: [brightness, 0.0, 0.0, 0.0] }
}

pub(super) struct PicturePass {
    filter: Filter,
    grade: PictureGrade,
    hdr: bool,
    brightness: f32,
}

impl PostPass for PicturePass {
    fn name(&self) -> &'static str {
        NAME
    }

    fn set_picture(&mut self, grade: PictureGrade) {
        self.grade = grade;
    }

    fn set_look(&mut self, look: &blackbox_gfx::ColourLook) {
        self.brightness = look.brightness;
    }

    fn set_display(&mut self, mapping: Option<Mapping>) {
        self.hdr = mapping.is_some();
    }

    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        self.filter.set_params(ctx.queue, &params(self.grade, self.hdr, ctx.night, self.brightness));
        let draw = Draw {
            entry: "fs_main",
            src: io.input,
            src2: io.input,
            target: io.output,
            format: io.output_format,
            blend: Blend::Replace,
        };
        self.filter.draw(ctx.device, encoder, &draw);
    }
}

impl PostChain {
    /// Keep the pass at its place among the effects exactly while it has something to draw.
    pub(super) fn set_picture(&mut self, device: &wgpu::Device, grade: PictureGrade) {
        if !grade.any() {
            let before = self.passes.len();
            self.remove(NAME);
            self.effect_count -= before - self.passes.len();
            return;
        }
        if !self.has(NAME) {
            let index = self.passes[..self.effect_count].iter().take_while(|pass| AFTER.contains(&pass.name())).count();
            let filter = Filter::new(device, NAME, &source()).with_pipeline_cache(self.cache.clone());
            let (hdr, brightness) = (self.display.is_some(), self.look.brightness);
            self.passes.insert(index, Box::new(PicturePass { filter, grade, hdr, brightness }));
            self.effect_count += 1;
        }
        for pass in &mut self.passes {
            pass.set_picture(grade);
        }
    }

    /// Whether the scene has to keep what is brighter than white: for an HDR display or for the tone curve of a look.
    pub(in crate::gpu) fn keeps_highlights(&self) -> bool {
        self.display.is_some() || self.settings.picture.keeps_highlights()
    }
}
