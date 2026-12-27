use super::{Bed, active, objects};
use kira::Frame;
use std::f32::consts::{FRAC_1_SQRT_2, FRAC_PI_2};

#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub enum Placement {
    #[default]
    Point,
    Player,
    Rain(bool),
    Rotor(f32),
    Siren,
    Vehicle,
    Strike(f32),
}

// Windows interleaving: FL FR FC LFE BL BR [SL SR]. A 5.1 endpoint
// may name the last pair side or back. Their intended angle is ±110°.
const FIVE: &[(f32, usize)] = &[(0., 2), (30., 1), (110., 5), (250., 4), (330., 0), (360., 2)];
const SEVEN: &[(f32, usize)] = &[(0., 2), (30., 1), (90., 7), (150., 5), (210., 4), (270., 6), (330., 0), (360., 2)];

pub(super) fn weights(channels: usize, azimuth: u16, place: Placement) -> Bed {
    let mut bed = [0.; 8];
    if place == Placement::Player {
        bed[0] = FRAC_1_SQRT_2;
        bed[1] = FRAC_1_SQRT_2;
        return bed;
    }
    let ring = match channels {
        6 => FIVE,
        _ => SEVEN,
    };
    let angle = f32::from(azimuth) * (360. / 65536.);
    for pair in ring.windows(2) {
        let ((start, a), (end, b)) = (pair[0], pair[1]);
        if angle > end {
            continue;
        }
        let (right, left) = ((angle - start) / (end - start) * FRAC_PI_2).sin_cos();
        bed[a] = left;
        bed[b] = right;
        break;
    }
    bed
}

/// Preserve L/R decorrelation and equal energy per side, leaving bass management
/// to the endpoint. 7.1 shares the surround component between rear and side.
pub(super) fn diffuse(bed: &mut [f32], channels: usize, frame: Frame, height: bool) {
    let mut frame = frame;
    if height {
        for (i, sample) in [frame.left, frame.right].into_iter().enumerate() {
            bed[objects::HEIGHT + i] += sample * 0.35;
            bed[objects::HEIGHT + i + 2] += sample * 0.35;
        }
        frame *= (1.0_f32 - 2. * 0.35 * 0.35).sqrt();
    }
    for (i, sample) in [frame.left, frame.right].into_iter().enumerate() {
        bed[i] += sample * FRAC_1_SQRT_2;
        if channels == 6 {
            bed[i + 4] += sample * FRAC_1_SQRT_2;
            continue;
        }
        bed[i + 4] += sample * 0.5;
        bed[i + 6] += sample * 0.5;
    }
}

#[derive(Default)]
pub(in crate::audio) struct Panner {
    id: u64,
    layout: usize,
    current: Bed,
    target: Bed,
    left: usize,
}

impl Panner {
    /// Move in gain space so a turn through zero doesn't cross the room.
    /// Normalize during the short ramp, including a large camera cut.
    fn next(&mut self) -> Bed {
        if self.left == 0 {
            return self.current;
        }
        let mut power = 0.;
        for (v, t) in self.current.iter_mut().zip(self.target) {
            *v += (t - *v) / self.left as f32;
            power += *v * *v;
        }
        self.left -= 1;
        let scale = power.sqrt().recip();
        self.current.map(|v| v * scale)
    }

    pub fn route(&mut self, frames: &mut [Frame], offset: usize, place: Placement, azimuth: u16, mono: bool) {
        active(|bus| {
            let lane = if bus.spatial {
                if self.id == 0 {
                    self.id = objects::identity();
                }
                bus.objects.lane(self.id, place, azimuth, frames)
            } else {
                None
            };
            let target = weights(bus.channels, azimuth, place);
            // Do not fade from a side channel which no longer exists.
            if self.layout != bus.channels {
                self.current = target;
                self.target = target;
                self.layout = bus.channels;
                self.left = 0;
            }
            if self.target != target {
                self.target = target;
                self.left = 128;
            }
            for (frame, bed) in frames.iter_mut().zip(&mut bus.group[offset..]) {
                let input = std::mem::replace(frame, Frame::ZERO);
                if let Placement::Rain(open) = place {
                    let level = if mono { FRAC_1_SQRT_2 } else { 1. };
                    diffuse(bed, bus.channels, input * level, open && bus.spatial && bus.objects.height);
                    continue;
                }
                let gains = self.next();
                let mid = (input.left + input.right) * if mono { 0.5 } else { FRAC_1_SQRT_2 };
                if let Some(channel) = lane {
                    bed[channel] += mid;
                } else {
                    for (gain, sample) in gains.into_iter().zip(bed.iter_mut()) {
                        *sample += gain * mid;
                    }
                }
                if !mono {
                    // An orthogonal side vector preserves anti-phase detail and
                    // stereo energy, including through speaker boundaries.
                    let side = (input.left - input.right) * FRAC_1_SQRT_2;
                    let projection = (gains[0] - gains[1]) * FRAC_1_SQRT_2;
                    let scale = side / (1. - projection * projection).sqrt();
                    bed[0] += scale * FRAC_1_SQRT_2;
                    bed[1] -= scale * FRAC_1_SQRT_2;
                    for (dst, gain) in bed.iter_mut().zip(gains) {
                        *dst -= projection * scale * gain;
                    }
                }
            }
        });
    }
}
