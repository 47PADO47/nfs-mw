//! Big shared textures at full size only near the camera (`docs/texture-streaming.md`).
//!
//! The shared sets stay loaded for the whole drive, and a texture mod can make them several gigabytes. They are read coarse
//! ([`nfsmw_data::world::FinerLevels`]): a big texture arrives without its finest levels. How far the finest levels can be seen follows
//! from the size of a texel on the objects that wear the texture (`spans.rs`), so each frame the stream compares the camera with where
//! those objects stand (`uses.rs`), reads what comes near on a thread of its own (`reader.rs`) and writes it within a byte budget. The
//! levels are there before they could be told from the coarse ones, and they are given back once the texture is far behind.

mod reader;
mod spans;
mod uses;

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};

use blackbox_gfx::{RenderBackend, TextureHandle};
use nfsmw_data::world::FinerLevels;

use reader::Reader;
pub(super) use spans::{TexelSpan, spans};
pub(super) use uses::{Use, uses};

/// How far ahead of the point where a texture's finest levels first show they are read, in metres: over a second at full speed.
const AHEAD: f32 = 130.0;
/// How far off a texture counts that shows at a place the view reaches soon: read after what shows now, before what lies ahead.
const SOON: f32 = 1.0;
/// How far beyond that a texture keeps them, so a car that turns around does not read them again.
const BEHIND: f32 = 130.0;
/// How far the camera moves between two looks at what is near.
const STEP: f32 = 6.0;
/// How much of itself the view's scale changes between two looks (the field of view widens with speed).
const VIEW_STEP: f32 = 0.04;
/// A temporal upscaler samples a level finer than the screen shows, so texels are told apart twice as far.
const UPSCALER_BIAS: f32 = 2.0;
/// Reads asked for at once while the world is shown, and before.
const MAX_READING: usize = 4;
const CONCEALED_MAX_READING: usize = 16;
/// Textures given back in one frame at most: each is a small copy on the GPU.
const DROPS_PER_FRAME: usize = 2;
/// Bytes of finer levels written per frame while the world is shown, while something in view lacks its finest levels (the camera
/// jumped: a car does not outrun the stream), and before the world is shown.
const BYTES_PER_FRAME: usize = 2 * 1024 * 1024;
const LATE_BYTES_PER_FRAME: usize = 8 * 1024 * 1024;
const CONCEALED_BYTES_PER_FRAME: usize = 64 * 1024 * 1024;

/// Whether the renderer in use can change the levels of a texture, so that textures are streamed.
static ENABLED: AtomicBool = AtomicBool::new(false);

/// Say whether textures are streamed: a game with a window says so when it starts, before anything is read, and the renderer once it is
/// there ([`RenderBackend::resizes_textures`]). Until this is called the textures are read whole. What was read coarse for a renderer
/// that turns out not to resize textures is made whole when it is uploaded.
pub(crate) fn set_enabled(on: bool) {
    ENABLED.store(on, Ordering::Relaxed);
}

pub(crate) fn enabled() -> bool {
    ENABLED.load(Ordering::Relaxed)
}

/// The name prefixes of the big textures that only placed objects wear: buildings, roads, terrain, trees, signs and other scenery.
/// The sky, effects, lights and the world's own lookups by name are not among them, so those are always whole.
const STREAMED: &[&str] =
    &["ARC_", "TRNS_", "TRN_", "TRS_", "TRT_", "OBJ_", "SGN_", "ORG_", "ADS_", "PAN_", "TER_", "RO_", "XW_", "XO_"];

/// Whether the game's shared texture with this name and name hash is read without its finest levels.
pub(crate) fn may_coarsen(name: &str, hash: u32) -> bool {
    STREAMED.iter().any(|prefix| name.starts_with(prefix)) && hash != super::local_lights::lantern::TEXTURE
}

/// Whether a texture a mod's set adds is: only the set's models wear those, but for the road's, which are looked up by name.
pub(crate) fn may_coarsen_added(name: &str) -> bool {
    !name.starts_with("ROAD_")
}

/// What a texture has now.
enum State {
    Coarse,
    Reading,
    /// The finer levels go to `target`, the texture that takes over: the next row is `row` of `level`, at byte `at`.
    Writing {
        target: TextureHandle,
        bytes: Vec<u8>,
        level: u32,
        row: u32,
        at: usize,
    },
    Full,
    /// The finer levels cannot be had; the texture stays coarse.
    Failed,
}

struct Item {
    handle: TextureHandle,
    finer: FinerLevels,
    /// How far the camera is from where the finest levels show, in metres; negative inside.
    gap: f32,
    /// Wanted wherever the camera is.
    pinned: bool,
    state: State,
}

/// A place the view reaches soon, and the pixels per radian it has there.
#[derive(Clone, Copy)]
struct RouteView {
    at: [f32; 2],
    view: f32,
}

/// Where the camera was at a look, how sharp its view was, and which world it looked at.
struct Look {
    centres: Vec<[f32; 2]>,
    route: Vec<RouteView>,
    view: f32,
    revision: u64,
}

/// Pixels per radian in the middle of a view `height` pixels high whose upper half spans the tangent `half`.
fn view_scale(height: f32, half: f32) -> f32 {
    height / (2.0 * half.max(0.05))
}

/// Whether the view's scale changed enough between two looks to look again.
fn zoomed(before: f32, now: f32) -> bool {
    (now / before - 1.0).abs() > VIEW_STEP
}

/// The streamed textures of a world.
#[derive(Default)]
pub(super) struct TextureStream {
    items: Vec<Item>,
    by_hash: HashMap<u32, usize>,
    reader: Option<Reader>,
    /// Pixels per radian in the middle of the view ([`TextureStream::set_view`]), and the picture's height in pixels.
    view: f32,
    height: f32,
    /// Places the view reaches soon ([`TextureStream::follow_route`]).
    route: Vec<RouteView>,
    /// What the last look was from.
    looked: Option<Look>,
    /// Items to read, nearest first, and items to give back, as of the last look.
    wanted: Vec<usize>,
    dropped: Vec<usize>,
}

impl TextureStream {
    /// Follow the coarse texture `handle`.
    pub(super) fn add(&mut self, handle: TextureHandle, finer: FinerLevels) {
        self.by_hash.insert(finer.name_hash, self.items.len());
        self.items.push(Item { handle, finer, gap: f32::INFINITY, pinned: false, state: State::Coarse });
        self.looked = None;
    }

    /// Keep the texture whole wherever the camera is: it is drawn by something that is not placed in the world.
    pub(super) fn pin(&mut self, hash: u32) {
        let Some(item) = self.by_hash.get(&hash).and_then(|&index| self.items.get_mut(index)) else { return };
        item.pinned = true;
        self.looked = None;
    }

    /// Whether a model with these textures wears a streamed one.
    pub(super) fn wears(&self, spans: &[TexelSpan]) -> bool {
        spans.iter().any(|span| self.by_hash.contains_key(&span.texture))
    }

    /// The metres one texel of the coarse texture `hash` covers where a repeat of the texture covers `metres`; `None` for a texture that
    /// is not streamed.
    fn texel(&self, hash: u32, metres: [f32; 2]) -> Option<(usize, f32)> {
        let &index = self.by_hash.get(&hash)?;
        let finer = &self.items[index].finer;
        let texel = (metres[0] / finer.width as f32).max(metres[1] / finer.height as f32);
        Some((index, texel * (1 << finer.levels) as f32))
    }

    /// The view is `height` pixels high and half of it spans the tangent `half`.
    pub(super) fn set_view(&mut self, height: u32, half: f32) {
        self.height = height as f32;
        self.view = view_scale(self.height, half);
    }

    /// Names the places the view reaches soon, when they are known: what shows there is read before it does. Each has the tangent
    /// of half its field of view, `None` for the view's own: a scene cuts to a long lens, which sees fine levels from far off.
    pub(super) fn follow_route(&mut self, places: impl Iterator<Item = ([f32; 2], Option<f32>)>) {
        let (height, own) = (self.height, self.view);
        self.route.clear();
        self.route
            .extend(places.map(|(at, half)| RouteView { at, view: half.map_or(own, |half| view_scale(height, half)) }));
    }

    /// Whether every texture whose finest levels could be seen from where the camera is has them.
    pub(super) fn sharp(&self) -> bool {
        self.items.iter().all(|item| item.gap > 0.0 || matches!(item.state, State::Full | State::Failed))
    }

    /// One frame: look at what is near when the camera moved or `revision` of the world changed, then take what was read a step on.
    pub(super) fn advance<'a>(
        &mut self,
        renderer: &mut dyn RenderBackend,
        centres: &[[f32; 2]],
        revision: u64,
        shown: bool,
        uses: impl Iterator<Item = &'a Use>,
    ) {
        if self.items.is_empty() {
            return;
        }
        let _trace = blackbox_trace::scope("World: texture streaming");
        if self.must_look(centres, revision) {
            self.look(centres, uses);
            self.looked =
                Some(Look { centres: centres.to_vec(), route: self.route.clone(), view: self.view, revision });
        }
        self.receive(renderer);
        let hurry = !self.sharp() || (!self.route.is_empty() && !self.wanted.is_empty());
        let (bytes, reads) = match (shown, !hurry) {
            (true, true) => (BYTES_PER_FRAME, MAX_READING),
            (true, false) => (LATE_BYTES_PER_FRAME, CONCEALED_MAX_READING),
            (false, _) => (CONCEALED_BYTES_PER_FRAME, CONCEALED_MAX_READING),
        };
        self.write(renderer, bytes);
        self.request(reads);
        self.give_back(renderer);
    }

    fn must_look(&self, centres: &[[f32; 2]], revision: u64) -> bool {
        let Some(last) = &self.looked else { return true };
        let moved = |(a, b): (&[f32; 2], &[f32; 2])| (a[0] - b[0]).hypot(a[1] - b[1]) > STEP;
        last.revision != revision
            || zoomed(last.view, self.view)
            || last.centres.len() != centres.len()
            || last.centres.iter().zip(centres).any(moved)
            || last.route.len() != self.route.len()
            || last.route.iter().zip(&self.route).any(|(a, b)| moved((&a.at, &b.at)) || zoomed(a.view, b.view))
    }

    fn look<'a>(&mut self, centres: &[[f32; 2]], uses: impl Iterator<Item = &'a Use>) {
        let pixels = UPSCALER_BIAS * self.view;
        for item in &mut self.items {
            item.gap = if item.pinned { f32::NEG_INFINITY } else { f32::INFINITY };
        }
        for used in uses {
            let Some(item) = self.items.get_mut(used.item) else { continue };
            let reach = used.texel * pixels;
            item.gap = item.gap.min(used.distance(centres) - reach);
            let shows = |place: &RouteView| used.distance(&[place.at]) <= used.texel * UPSCALER_BIAS * place.view;
            if item.gap > SOON && self.route.iter().any(shows) {
                item.gap = SOON;
            }
        }
        let items = &self.items;
        let gap = |index: &usize| items[*index].gap;
        self.wanted = (0..items.len()).filter(|i| gap(i) < AHEAD && matches!(items[*i].state, State::Coarse)).collect();
        self.wanted.sort_by(|a, b| gap(b).total_cmp(&gap(a)));
        self.dropped =
            (0..items.len()).filter(|i| gap(i) > AHEAD + BEHIND && matches!(items[*i].state, State::Full)).collect();
    }

    /// Ask for the nearest textures that lack their finest levels, a few at a time so the order stays right while the camera moves.
    fn request(&mut self, most: usize) {
        if self.wanted.is_empty() {
            return;
        }
        let busy = |item: &&Item| matches!(item.state, State::Reading | State::Writing { .. });
        let mut free = most.saturating_sub(self.items.iter().filter(busy).count());
        while free > 0
            && let Some(index) = self.wanted.pop()
        {
            let item = &mut self.items[index];
            if !matches!(item.state, State::Coarse) {
                continue;
            }
            let asked = self.reader.get_or_insert_with(Reader::start).request(index, item.finer.clone());
            item.state = if asked { State::Reading } else { State::Failed };
            free -= 1;
        }
    }

    /// Make a texture of the full size for each read that is done.
    fn receive(&mut self, renderer: &mut dyn RenderBackend) {
        let Some(reader) = &self.reader else { return };
        while let Some((index, read)) = reader.poll() {
            let item = &mut self.items[index];
            let bytes = match read {
                Ok(bytes) => bytes,
                Err(error) => {
                    log::warn!("texture 0x{:08X} stays coarse: {error}", item.finer.name_hash);
                    item.state = State::Failed;
                    continue;
                }
            };
            let size = [item.finer.width, item.finer.height];
            item.state = match renderer.begin_texture_resize(item.handle, size) {
                Some(target) => State::Writing { target, bytes, level: 0, row: 0, at: 0 },
                None => State::Failed,
            };
        }
    }

    /// Write rows of the finer levels until `budget` bytes are spent.
    fn write(&mut self, renderer: &mut dyn RenderBackend, budget: usize) {
        let mut left = budget;
        for item in &mut self.items {
            let State::Writing { target, bytes, level, row, at } = &mut item.state else { continue };
            while left > 0 && *level < item.finer.levels {
                let ([_, height], size) = item.finer.level(*level);
                // Compressed rows are four texels high.
                let row_bytes = size / (height.div_ceil(4) as usize);
                let rows = (left / row_bytes).max(1).min(((height - *row).div_ceil(4)) as usize);
                let end = *at + rows * row_bytes;
                renderer.write_texture_rows(*target, *level, *row, &bytes[*at..end]);
                left = left.saturating_sub(end - *at);
                *at = end;
                *row += rows as u32 * 4;
                if *row >= height {
                    (*level, *row) = (*level + 1, 0);
                }
            }
            if *level < item.finer.levels {
                return;
            }
            item.state = match renderer.finish_texture_resize(item.handle, *target) {
                true => State::Full,
                false => State::Failed,
            };
        }
    }

    /// Give the finest levels of textures that are far away back.
    fn give_back(&mut self, renderer: &mut dyn RenderBackend) {
        for _ in 0..DROPS_PER_FRAME {
            let Some(index) = self.dropped.pop() else { return };
            let item = &mut self.items[index];
            if !matches!(item.state, State::Full) {
                continue;
            }
            let size = [item.finer.width >> item.finer.levels, item.finer.height >> item.finer.levels];
            let Some(coarse) = renderer.begin_texture_resize(item.handle, size) else { continue };
            renderer.finish_texture_resize(item.handle, coarse);
            item.state = State::Coarse;
        }
    }

    /// Free what is half way. The textures themselves belong to the shared sets.
    pub(super) fn release(&mut self, renderer: &mut dyn RenderBackend) {
        for item in std::mem::take(self).items {
            if let State::Writing { target, .. } = item.state {
                renderer.destroy_texture(target);
            }
        }
    }
}

#[cfg(test)]
#[path = "texture_stream/tests.rs"]
mod tests;
