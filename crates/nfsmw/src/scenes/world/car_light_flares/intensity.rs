//! One ordered native marker traversal, independent of profile layering or draw cadence.
use super::emergency;
use crate::scenes::world::car_lights::{CarLights, Kind, Lamp, LampState};
use nfsmw_data::car::indicators::{Colour, End};

/// How much of a tail lamp's flare goes while the amber indicator beside it is lit: the red would drown it.
const TAIL_YIELDS: f32 = 0.85;

pub(in crate::scenes::world) fn samples(
    lamps: &CarLights,
    state: LampState,
) -> impl Iterator<Item = (&Lamp, f32)> + Clone {
    let live = state.emergency & !state.broken;
    let colors = [emergency::RED, emergency::BLUE].map(|mask| f32::from(u8::from(live & mask != 0)));
    let pulse = emergency::colour_pulse(state.time);
    let head = emergency::headlight_wigwag(state.time, state.emergency);
    let shared = [true, false].map(|left| signals_with_brake_lamp(lamps, left));
    lamps.flare_lamps(state.adaptive).iter().enumerate().scan(colors, move |colors, (ordinal, lamp)| {
        let side = usize::from(lamp.at.y <= 0.0);
        // A red lamp that signals does not brake at the same time.
        let signals = shared[side] && state.indicators[side].is_some();
        let intensity = match lamp.kind {
            Kind::Daytime => {
                f32::from(state.optics.daytime == crate::garage::vehicle_lighting::Daytime::Separate)
                    * state.day_level()
                    * 0.55
            }
            Kind::Head => {
                let gain = match lamp.flags {
                    1 => head[0],
                    2 => head[1],
                    _ => 1.0,
                };
                state.front_level() * gain
            }
            Kind::Tail => match state.brake > 0.0 && !signals {
                true => 1.0,
                false if state.adaptive => 0.20 * state.beam_level() + 0.5 * state.nos_glow.clamp(0.0, 2.0),
                false => 0.5 + 0.5 * state.nos_glow.clamp(0.0, 2.0),
            },
            Kind::CentreBrake => f32::from(u8::from(state.brake > 0.0)),
            Kind::Reverse => f32::from(u8::from(state.reverse)),
            Kind::Siren(red) => {
                let index = usize::from(!red);
                colors[index] *= pulse[index];
                colors[index]
            }
            Kind::SirenBright(red) => {
                let index = usize::from(!red);
                colors[index] * pulse[index]
            }
            Kind::SirenWhite => emergency::white_intensity(state.time, ordinal, state.emergency, state.broken),
            Kind::SirenOrange => 1.0,
        };
        let intensity = match lamp.kind {
            Kind::Tail if !signals => intensity * (1.0 - TAIL_YIELDS * state.indicators[side].unwrap_or_default()),
            _ => intensity,
        };
        let intensity = match lamp.flags & state.broken != 0 || state.dark {
            true => 0.0,
            false => intensity,
        };
        Some((lamp, intensity))
    })
}

/// Whether the brake lamp on a side is the indicator too, as on many American cars.
fn signals_with_brake_lamp(lamps: &CarLights, left: bool) -> bool {
    let mut own = lamps.indicators().iter().filter(|lamp| lamp.left == left && lamp.end == End::Rear);
    own.any(|lamp| lamp.colour == Colour::Red)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lights() -> CarLights {
        let lamps = [Kind::Head, Kind::Tail, Kind::CentreBrake, Kind::Reverse].map(|kind| Lamp {
            direction: glam::Vec3::X,
            at: glam::Vec3::ZERO,
            kind,
            flags: 0,
        });
        CarLights::new(lamps.to_vec())
    }

    #[test]
    fn adaptive_running_lights_and_brakes_are_independent() {
        let levels = |state| samples(&lights(), state).map(|(_, level)| level).collect::<Vec<_>>();
        let day = LampState { adaptive: true, daytime_running: true, ..Default::default() };
        assert_eq!(levels(day), [0.30, 0.0, 0.0, 0.0]);
        assert_eq!(levels(LampState { brake: 1.0, ..day }), [0.30, 1.0, 1.0, 0.0]);
        let night = LampState { headlights: true, daytime_running: false, ..day };
        assert_eq!(levels(night), [1.0, 0.20, 0.0, 0.0]);
        assert_eq!(levels(LampState { brake: 1.0, ..night }), [1.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn the_brake_lamp_beside_a_lit_indicator_yields_to_it() {
        let tail = |y: f32| Lamp { direction: glam::Vec3::NEG_X, at: glam::Vec3::Y * y, kind: Kind::Tail, flags: 0 };
        let lamps = CarLights::new(vec![tail(0.7), tail(-0.7)]);
        let braking = LampState { brake: 1.0, ..Default::default() };
        let levels = |state| samples(&lamps, state).map(|(_, level)| level).collect::<Vec<_>>();
        assert_eq!(levels(braking), [1.0, 1.0]);
        let left = levels(LampState { indicators: [Some(1.0), None], ..braking });
        assert!(left[0] < 0.2 && left[1] == 1.0, "{left:?}");
    }

    #[test]
    fn a_red_lamp_that_signals_does_not_brake_at_the_same_time() {
        use crate::scenes::world::car_lights::{Indicator, Lens};
        let tail = |y: f32| Lamp { direction: glam::Vec3::NEG_X, at: glam::Vec3::Y * y, kind: Kind::Tail, flags: 0 };
        let red = |left| Indicator { left, end: End::Rear, colour: Colour::Red, lens: Lens::default(), flags: 0 };
        let lamps = CarLights::new(vec![tail(0.7), tail(-0.7)]).with_indicators(vec![red(true), red(false)]);
        for level in [0.0, 1.0] {
            let state = LampState { brake: 1.0, indicators: [None, Some(level)], ..Default::default() };
            let levels: Vec<_> = samples(&lamps, state).map(|(_, level)| level).collect();
            assert_eq!(levels, [1.0, 0.5], "the other side still brakes");
        }
    }

    #[test]
    fn a_dark_car_shines_no_lamp_not_even_the_tail_glow() {
        let lit = LampState { headlights: true, reverse: true, ..Default::default() };
        let levels = |state| samples(&lights(), state).map(|(_, level)| level).collect::<Vec<_>>();
        assert_eq!(levels(lit), [1.0, 0.5, 0.0, 1.0], "head, the tail's resting glow, no brake, reverse");
        assert!(levels(LampState { dark: true, brake: 1.0, ..lit }).iter().all(|level| *level == 0.0));
    }
}
