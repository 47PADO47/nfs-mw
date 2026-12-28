//! Multichannel extension to Kira's stereo graph. Only active inside a device render.
//! Kira processes each sub-track depth-first, then its effects and volume, then
//! the parent. A routed child returns unity through the actual group fader. Its
//! parent consumes that envelope and the group's wide samples together. Nothing
//! from the child is also submitted to the stereo sum. Master works the same way.
#[cfg(test)]
pub(super) mod audit;
pub(super) mod moment;
pub(super) mod objects;
mod pan;
pub(super) mod scene;
#[cfg(test)]
mod tests;
pub(super) use pan::{Panner, Placement};
use std::cell::RefCell;

use kira::Frame;
#[cfg(any(windows, test))]
use kira::backend::Renderer;
use kira::effect::{Effect, EffectBuilder};
use kira::info::Info;
use kira::track::{TrackBuilder, TrackHandle};

use super::OutputManager;

pub(super) const BLOCK: usize = 128;
type Bed = [f32; 8];
#[cfg(any(windows, test))]
use objects::{DYNAMIC, LIMIT};
use objects::{Objects, WIDTH};
type Block = [[f32; WIDTH]; BLOCK];

pub(super) struct Bus {
    pub(super) channels: usize,
    pub(super) group: Block,
    main: Block,
    objects: Objects,
    spatial: bool,
}

thread_local! {
    // All reads and writes are synchronous on the thread running Renderer::process.
    // Other renderers (silent video capture, replay, stereo) never enter this scope.
    static BUS: RefCell<Option<Box<Bus>>> = const { RefCell::new(None) };
}

pub(super) fn enabled() -> bool {
    BUS.with_borrow(Option::is_some)
}

pub(super) fn active(f: impl FnOnce(&mut Bus)) {
    BUS.with_borrow_mut(|bus| {
        if let Some(bus) = bus {
            f(bus);
        }
    });
}

#[cfg(any(windows, test))]
pub(super) struct Mixer {
    bus: Option<Box<Bus>>,
}

#[cfg(any(windows, test))]
impl Default for Mixer {
    fn default() -> Self {
        Self {
            bus: Some(Box::new(Bus {
                channels: 0,
                group: [[0.; WIDTH]; BLOCK],
                main: [[0.; WIDTH]; BLOCK],
                objects: Objects::default(),
                spatial: false,
            })),
        }
    }
}

#[cfg(any(windows, test))]
impl Mixer {
    pub fn render(&mut self, renderer: &mut Renderer, out: &mut [f32], channels: usize) {
        self.mix(renderer, out, channels, channels);
    }

    pub fn wanted(&self) -> usize {
        self.bus.as_ref().unwrap().objects.wanted()
    }

    pub fn spatial(
        &mut self,
        renderer: &mut Renderer,
        out: &mut [f32],
        count: usize,
        height: bool,
    ) -> [[f32; 3]; LIMIT] {
        let bus = self.bus.as_mut().unwrap();
        bus.spatial = true;
        bus.objects.begin(count, height);
        self.mix(renderer, out, 8, WIDTH);
        let bus = self.bus.as_mut().unwrap();
        bus.spatial = false;
        bus.objects.positions
    }

    fn mix(&mut self, renderer: &mut Renderer, out: &mut [f32], channels: usize, stride: usize) {
        renderer.on_start_processing();
        if channels <= 2 {
            renderer.process(out, channels as u16);
            return;
        }
        let mut gain = [0.; BLOCK * 2];
        self.bus.as_mut().unwrap().channels = channels;
        BUS.set(self.bus.take());
        for dst in out.chunks_mut(BLOCK * stride) {
            let count = dst.len() / stride;
            renderer.process(&mut gain[..count * 2], 2);
            active(|bus| {
                for ((frame, row), master) in
                    dst.chunks_exact_mut(stride).zip(&mut bus.main).zip(gain.as_chunks::<2>().0)
                {
                    for (sample, value) in frame.iter_mut().zip(row.iter()) {
                        *sample = (*value * master[0]).clamp(-1., 1.);
                    }
                    *row = [0.; WIDTH];
                }
            });
        }
        self.bus = BUS.take();
    }
}

pub(super) enum Tap {
    Group,
    Centre,
    Return,
    Master,
}

impl EffectBuilder for Tap {
    type Handle = ();
    fn build(self) -> (Box<dyn Effect>, ()) {
        (Box::new(self), ())
    }
}

impl Effect for Tap {
    fn process(&mut self, input: &mut [Frame], _: f64, _: &Info) {
        active(|bus| {
            for ((frame, group), main) in input.iter_mut().zip(&mut bus.group).zip(&mut bus.main) {
                match self {
                    Self::Group => {
                        group[0] += frame.left;
                        group[1] += frame.right;
                    }
                    Self::Centre => {
                        group[2] += (frame.left + frame.right) * std::f32::consts::FRAC_1_SQRT_2;
                    }
                    Self::Return => {
                        let end = if bus.spatial { WIDTH } else { bus.channels };
                        for (dst, src) in main[..end].iter_mut().zip(group.iter()) {
                            *dst += *src * frame.left;
                        }
                        *group = [0.; WIDTH];
                        *frame = Frame::ZERO;
                        continue;
                    }
                    Self::Master => {
                        main[0] += frame.left;
                        main[1] += frame.right;
                    }
                }
                *frame = Frame::from_mono(1.);
            }
        });
    }
}

/// Keep each parent alive even while its newly queued child is not visible yet.
pub(super) fn group(
    manager: &mut OutputManager,
    parents: &mut Vec<TrackHandle>,
    tap: Tap,
) -> Result<TrackHandle, String> {
    let mut outer = TrackBuilder::new().sound_capacity(1).sub_track_capacity(1);
    outer.add_effect(Tap::Return);
    let mut parent = manager.add_sub_track(outer)?;
    let mut inner = TrackBuilder::new();
    inner.add_effect(tap);
    let child = parent.add_sub_track(inner).map_err(|e| e.to_string())?;
    parents.push(parent);
    Ok(child)
}

pub(super) fn reflections(input: &mut [Frame], covered: bool) {
    active(|bus| {
        for (frame, bed) in input.iter_mut().zip(&mut bus.main) {
            pan::diffuse(bed, bus.channels, *frame, covered && bus.spatial && bus.objects.height);
            *frame = Frame::ZERO;
        }
    });
}

/// If the provider revokes an object between GetBuffer and SetPosition,
/// return this update's mono samples to the bed without advancing time again.
#[cfg(any(windows, test))]
pub(super) fn fold_object(samples: &mut [f32], slot: usize, [x, _, z]: [f32; 3]) {
    let fraction = x.atan2(-z) / std::f32::consts::TAU;
    let angle = (fraction * 65536.) as i32 as u16;
    let gains = pan::weights(8, angle, Placement::Point);
    for frame in samples.as_chunks_mut::<WIDTH>().0 {
        let mono = std::mem::take(&mut frame[DYNAMIC + slot]);
        for (dst, gain) in frame.iter_mut().zip(gains) {
            *dst = (*dst + mono * gain).clamp(-1., 1.);
        }
    }
}
