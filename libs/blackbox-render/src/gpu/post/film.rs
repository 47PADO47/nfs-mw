//! Film grain, lens bend and colour fringes (`blackbox_gfx::FilmEffects`): one pass on the upscaled picture, so an
//! upscaler neither smooths the grain nor sees a bent image. It follows everything else on the lens and comes before
//! the display mapping; the UI is drawn after the chain. The rear-view mirror gets none (see `PostChain::encode_timed`).

use std::time::{Duration, Instant};

use super::filter::{Blend, Draw, Filter, Params, filter_source};
use super::{Extent, PassContext, PassIo, PostChain, PostPass};
use blackbox_gfx::{FilmEffects, LensBend};

/// The name the chain knows the pass by.
pub(super) const NAME: &str = "film";
/// The grain changes this often, whatever the frame rate: cinema's pace, so it stays visible at 200 frames a second.
const GRAIN_RATE: f32 = 24.0;
/// The deviation of full grain in the middle tones, display encoded.
const MAX_GRAIN: f32 = 0.08;
/// How far red and blue drift at a corner at full strength, as a share of the distance from the centre.
const MAX_FRINGE: f32 = 0.003;
/// Grain on a picture this many pixels high is a pixel wide; on a higher one it grows along.
const GRAIN_LINES: f32 = 1440.0;

pub(super) fn source() -> String {
    filter_source(include_str!("../../shaders/film.wgsl"))
}

/// The grain picture shown after `running`.
pub(super) fn seed(running: Duration) -> u32 {
    (running.as_secs_f64() * f64::from(GRAIN_RATE)) as u32
}

/// The parameter block for `film` on an output of `lines` pixels high; `same_size` when it reads a picture of the
/// size it writes.
pub(super) fn params(film: FilmEffects, lines: u32, seed: u32, same_size: bool) -> Params {
    let film = film.sanitized();
    let size = (lines as f32 / GRAIN_LINES).max(1.0);
    Params {
        a: [LensBend::new(film.lens).amount(), film.fringe * MAX_FRINGE, film.grain * MAX_GRAIN, size],
        // Whole numbers this small are exact.
        b: [(seed & 0x007f_ffff) as f32, f32::from(same_size), 0.0, 0.0],
    }
}

pub(super) struct FilmPass {
    filter: Filter,
    film: FilmEffects,
    started: Instant,
}

impl PostPass for FilmPass {
    fn name(&self) -> &'static str {
        NAME
    }

    fn extent(&self) -> Extent {
        Extent::Output
    }

    fn set_film(&mut self, film: FilmEffects) {
        self.film = film;
    }

    fn encode(&mut self, ctx: &PassContext<'_>, io: &PassIo<'_>, encoder: &mut wgpu::CommandEncoder) {
        let same_size = io.input_size == io.output_size;
        let params = params(self.film, io.output_size.1, seed(self.started.elapsed()), same_size);
        self.filter.set_params(ctx.queue, &params);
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
    /// Keep the pass in the chain exactly while one of the effects is on.
    pub(super) fn set_film(&mut self, device: &wgpu::Device, film: FilmEffects) {
        if !film.any() {
            self.remove(NAME);
            return;
        }
        if !self.has(NAME) {
            let filter = Filter::new(device, NAME, &source()).with_pipeline_cache(self.cache.clone());
            self.insert(usize::MAX, Box::new(FilmPass { filter, film, started: Instant::now() }));
        }
        for pass in &mut self.passes {
            pass.set_film(film);
        }
    }
}
