//! Tests for the cluster's logic that needs no drawing: the spring and the pulses, the memory between frames, the rev
//! bands and the shift cue, the units, the charges' states and the advanced row's fields. They run on a `HudState` set by
//! hand, with no game data and no GPU.

use std::sync::Arc;

use blackbox_vehicle::drivetrain::{DragReadout, DragShift, DragWindow};

use super::super::feed::CustomFeed;
use super::super::tokens::Motion;
use super::advanced::{Field, fields, load_percent, rpm_text};
use super::charges::{SLICES, nitrous, speedbreaker};
use super::launch::{covers, zone};
use super::memory::{Memory, Moment, Pulse, SPEEDBREAKER_HIDE_S, Spring};
use super::revs::{
    Band, HOT_OF_RED_LINE, SEGMENTS, angle, band, hot_start, lit, rev_fraction, segment_band, shift_cue,
};
use super::speed::{digits, gear_text, unit};
use crate::hud::{HudState, HudTelemetry, PursuitHud, TireCondition, VehicleCondition};
use crate::settings::hud::HudSettings;
use crate::settings::{SpeedUnits, Transmission};

const SETTLE: f32 = Motion::FULL.speed_spring;

/// A car at `rpm` with an 8000 rpm engine, a 7000 rpm red line and the gearbox's shift point `shift_up`.
fn revving(rpm: f32, shift_up: Option<f32>) -> HudState {
    HudState {
        rpm,
        max_rpm: 8000.0,
        red_line: 7000.0,
        telemetry: HudTelemetry { shift_up_rpm: shift_up, ..HudTelemetry::default() },
        ..HudState::default()
    }
}

/// A car on the line at `rpm`, with the perfect start from 5000 to 6500 rpm.
fn on_the_line(rpm: f32) -> HudState {
    let state = revving(rpm, Some(6000.0));
    let telemetry = HudTelemetry { launch_band: Some((5000.0, 6500.0)), ..state.telemetry };
    HudState { perfect_launch_range: (5000.0..=6500.0).contains(&rpm), telemetry, ..state }
}

#[test]
fn the_perfect_starts_zone_has_the_bands_own_ends() {
    let (from, to) = zone(&on_the_line(900.0)).expect("shown before the revs are there");
    assert!((from - angle(5000.0 / 8000.0)).abs() < 1e-4 && (to - angle(6500.0 / 8000.0)).abs() < 1e-4);
    assert_eq!(zone(&revving(5500.0, None)), None, "gone once the car has left the line");
}

#[test]
fn the_ticks_on_the_zone_turn_only_with_the_revs_in_it() {
    let middle = angle(5700.0 / 8000.0);
    assert_eq!(
        [4900.0, 5000.0, 6500.0, 6600.0].map(|rpm| covers(&on_the_line(rpm), middle)),
        [false, true, true, false]
    );
    assert!(!covers(&on_the_line(5500.0), angle(0.5)), "a tick beside it stays as it is");
}

#[test]
fn on_the_line_no_shift_is_called_and_the_drag_window_waits() {
    assert!(!shift_cue(&on_the_line(6800.0), Transmission::Manual));
    let window = DragWindow { good: 5500.0, perfect: 6000.0 };
    let drag = DragReadout { heat: 0.0, potential: Some(DragShift::Perfect), last: None, window: Some(window) };
    let mut hud = on_the_line(6200.0);
    hud.telemetry.drag = Some(drag);
    assert!((0..SEGMENTS).all(|index| !matches!(segment_band(index, &hud), Band::Good | Band::Perfect)));
    assert!(!shift_cue(&hud, Transmission::Manual));
    hud.telemetry.launch_band = None;
    assert!((0..SEGMENTS).any(|index| segment_band(index, &hud) == Band::Perfect), "back when the car has left");
    assert!(shift_cue(&hud, Transmission::Manual));
}

#[test]
fn the_revs_do_not_trail_on_the_line() {
    let mut memory = Memory::default();
    memory.step(&frame(&on_the_line(1000.0), 0.0, HudSettings::default()), false);
    let shown = memory.step(&frame(&on_the_line(5000.0), 1.0 / 60.0, HudSettings::default()), false);
    assert_eq!(shown.revs, 5000.0 / 8000.0);
}

/// The feed of `hud` at `elapsed` seconds on the frame clock, one 60 Hz frame long.
fn frame(hud: &HudState, elapsed: f32, settings: HudSettings) -> CustomFeed {
    CustomFeed {
        hud: Arc::new(hud.clone()),
        settings,
        elapsed_s: elapsed,
        delta_s: 1.0 / 60.0,
        ..CustomFeed::default()
    }
}

#[test]
fn the_spring_starts_on_its_target_and_settles_a_step_within_two_percent_in_about_60_ms_without_overshoot() {
    let mut spring = Spring::default();
    assert_eq!(spring.value(), None);
    assert_eq!(spring.step(0.0, 1.0 / 60.0, SETTLE), 0.0, "the first step starts on the target");
    // A step from 0 to 100, in 5 ms frames.
    let mut previous = 0.0;
    for frame in 1..=13 {
        let value = spring.step(100.0, 0.005, SETTLE);
        assert!(value <= 100.0, "never past the target: {value} at frame {frame}");
        assert!(value >= previous, "never back: {value} after {previous}");
        previous = value;
        if frame == 6 {
            assert!(value < 98.0, "30 ms in, still on its way: {value}");
        }
    }
    assert!(previous >= 98.0, "65 ms in, within 2%: {previous}");
    let settled = (0..100).map(|_| spring.step(100.0, 0.005, SETTLE)).last().expect("steps");
    assert!((settled - 100.0).abs() < 1e-3, "it comes to rest on the target: {settled}");
}

#[test]
fn the_spring_does_not_depend_on_the_frame_rate() {
    let (mut coarse, mut fine) = (Spring::default(), Spring::default());
    coarse.step(0.0, 0.0, SETTLE);
    fine.step(0.0, 0.0, SETTLE);
    let one = coarse.step(50.0, 0.03, SETTLE);
    let many = (0..6).map(|_| fine.step(50.0, 0.005, SETTLE)).last().expect("steps");
    assert!((one - many).abs() < 1e-3, "one 30 ms step {one} against six 5 ms steps {many}");
}

#[test]
fn the_spring_holds_without_time_and_lands_after_a_long_pause() {
    let mut spring = Spring::default();
    spring.step(10.0, 0.0, SETTLE);
    assert_eq!(spring.step(90.0, 0.0, SETTLE), 10.0, "no time, no move");
    let landed = spring.step(90.0, 5.0, SETTLE);
    assert!(landed <= 90.0 && (landed - 90.0).abs() < 1e-3, "a long frame lands on the target: {landed}");
    assert_eq!(spring.step(40.0, 0.016, 0.0), 40.0, "no settling time snaps to the target");
}

#[test]
fn a_pulse_fires_once_per_rising_edge() {
    let motion = Motion::FULL;
    let mut pulse = Pulse::default();
    assert!(!pulse.follow(false, 0.0));
    assert_eq!(pulse.level(0.0, &motion), 0.0, "no pulse before any edge");
    assert!(pulse.follow(true, 1.0), "the rising edge starts it");
    assert_eq!(pulse.level(1.0, &motion), 1.0);
    let midway = pulse.level(1.2, &motion);
    assert!(midway > 0.0 && midway < 1.0, "it fades over 400 ms: {midway}");
    for frame in 1..120 {
        assert!(!pulse.follow(true, 1.0 + frame as f32 / 60.0), "no repeat while the condition holds");
    }
    assert_eq!(pulse.level(2.0, &motion), 0.0, "over after its 400 ms");
    assert!(!pulse.follow(false, 3.0));
    assert!(pulse.follow(true, 3.5), "a new edge once the condition has been off");
    assert_eq!(pulse.level(3.5, &motion), 1.0);
}

#[test]
fn under_motion_reduction_the_pulse_is_a_static_highlight_as_long() {
    let motion = Motion::REDUCED;
    let mut pulse = Pulse::default();
    pulse.follow(true, 1.0);
    assert_eq!(pulse.level(1.0, &motion), 1.0);
    assert_eq!(pulse.level(1.0 + motion.pulse * 0.9, &motion), 1.0, "held, not fading");
    assert_eq!(pulse.level(1.01 + motion.pulse, &motion), 0.0, "for as long as the pulse");
}

#[test]
fn the_nitrous_pulse_follows_the_burn_and_a_car_without_nitrous_has_none() {
    let settings = HudSettings::default();
    let burning = HudState {
        has_nos: true,
        nos: 1.0,
        telemetry: HudTelemetry { nos_burning: true, ..HudTelemetry::default() },
        ..HudState::default()
    };
    let idle = HudState { telemetry: HudTelemetry::default(), ..burning.clone() };
    let mut memory = Memory::default();
    assert_eq!(memory.step(&frame(&idle, 0.0, settings), false).nos_pulse, 0.0);
    assert_eq!(memory.step(&frame(&burning, 0.1, settings), false).nos_pulse, 1.0, "the burn starts: the pulse");
    assert!(memory.step(&frame(&burning, 0.3, settings), false).nos_pulse > 0.0);
    assert_eq!(memory.step(&frame(&burning, 1.0, settings), false).nos_pulse, 0.0, "the burn goes on: no repeat");
    assert_eq!(memory.step(&frame(&burning, 2.0, settings), false).nos_pulse, 0.0);
    memory.step(&frame(&idle, 2.5, settings), false);
    assert_eq!(memory.step(&frame(&burning, 3.0, settings), false).nos_pulse, 1.0, "a new burn, a new pulse");

    let mut without = Memory::default();
    let no_part = HudState { has_nos: false, ..burning };
    assert_eq!(without.step(&frame(&no_part, 0.0, settings), false).nos_pulse, 0.0, "no nitrous, no pulse");
}

#[test]
fn the_memory_steps_once_per_frame() {
    let settings = HudSettings::default();
    let (idle, revved) = (revving(1000.0, None), revving(6000.0, None));
    let mut once = Memory::default();
    let mut twice = Memory::default();
    once.step(&frame(&idle, 0.0, settings), false);
    twice.step(&frame(&idle, 0.0, settings), false);
    let a = once.step(&frame(&revved, 0.02, settings), false);
    twice.step(&frame(&revved, 0.02, settings), false);
    let b = twice.step(&frame(&revved, 0.02, settings), false);
    assert_eq!(a, b, "a second layout of the same frame does not run the spring again");
    assert!(a.revs > 0.125 && a.revs < 0.75, "the bar is on its way: {}", a.revs);
}

#[test]
fn the_speedbreaker_rests_after_a_while_full_in_free_roam_only() {
    let settings = HudSettings::default();
    let full = HudState { speedbreaker: 1.0, ..HudState::default() };
    let mut memory = Memory::default();
    assert!(!memory.step(&frame(&full, 10.0, settings), false).speedbreaker_hidden);
    assert!(!memory.step(&frame(&full, 10.0 + SPEEDBREAKER_HIDE_S - 0.1, settings), false).speedbreaker_hidden);
    assert!(memory.step(&frame(&full, 10.0 + SPEEDBREAKER_HIDE_S, settings), false).speedbreaker_hidden, "rested");
    let used = HudState { speedbreaker_active: true, ..full.clone() };
    assert!(!memory.step(&frame(&used, 14.0, settings), false).speedbreaker_hidden, "back as soon as it is used");

    let chased = HudState { pursuit: Some(PursuitHud::default()), ..full };
    let mut pursuit = Memory::default();
    pursuit.step(&frame(&chased, 0.0, settings), false);
    assert!(!pursuit.step(&frame(&chased, 60.0, settings), false).speedbreaker_hidden, "it stays in a pursuit");
}

#[test]
fn the_rev_bands_start_at_the_shift_point_and_turn_red_past_the_red_line() {
    let hud = revving(0.0, Some(6000.0));
    assert_eq!(hot_start(&hud), 6000.0);
    assert_eq!(band(5990.0, 6000.0, 7000.0), Band::Normal, "just below the shift point");
    assert_eq!(band(6500.0, 6000.0, 7000.0), Band::Hot, "past it");
    assert_eq!(band(7100.0, 6000.0, 7000.0), Band::Red, "past the red line");
    // The ticks are 167 rpm each: the 37th is the first to reach past the shift point, the 43rd past the red line.
    assert_eq!([0, 35, 36, 41, 42, SEGMENTS - 1].map(|index| segment_band(index, &hud)), {
        [Band::Normal, Band::Normal, Band::Hot, Band::Hot, Band::Red, Band::Red]
    });
}

#[test]
fn without_a_shift_point_the_tall_band_starts_short_of_the_red_line() {
    let hud = revving(0.0, None);
    assert_eq!(hot_start(&hud), HOT_OF_RED_LINE * 7000.0);
    assert!(Band::Hot.length() > Band::Normal.length(), "the bands read by shape too");
    assert_eq!(Band::Red.length(), Band::Hot.length());
}

#[test]
fn the_rev_bar_fills_smoothly_through_the_segment_under_its_end() {
    assert_eq!(rev_fraction(&revving(4000.0, None)), 0.5);
    assert_eq!(rev_fraction(&HudState { max_rpm: 0.0, ..revving(4000.0, None) }), 0.0, "no engine, no revs");
    assert_eq!([0, 1, 2, 3].map(|index| lit(index, 4, 0.625)), [1.0, 1.0, 0.5, 0.0]);
    assert_eq!(lit(0, 4, f32::NAN), 0.0);
}

#[test]
fn the_shift_cue_shows_for_the_automatic_box_wish_and_for_manual_past_the_shift_point() {
    let wish = HudState { shift_light: true, ..revving(5000.0, Some(6000.0)) };
    assert!(shift_cue(&wish, Transmission::Automatic), "the box wants the next gear");
    assert!(shift_cue(&wish, Transmission::Manual));
    let high = revving(6100.0, Some(6000.0));
    assert!(!shift_cue(&high, Transmission::Automatic), "the automatic box shifts by itself");
    assert!(shift_cue(&high, Transmission::Manual), "manual, past the shift point");
    assert!(shift_cue(&revving(6000.0, Some(6000.0)), Transmission::Manual), "manual, at the shift point");
    assert!(!shift_cue(&revving(5900.0, Some(6000.0)), Transmission::Manual), "manual, below it");
    assert!(!shift_cue(&revving(7900.0, None), Transmission::Manual), "the top gear has no next gear");
}

#[test]
fn the_gear_reads_r_n_or_its_number() {
    assert_eq!(gear_text(-1), "R");
    assert_eq!(gear_text(0), "N");
    assert_eq!(gear_text(4), "4");
}

#[test]
fn the_digits_follow_the_unit() {
    // 83.2 m/s is 299.52 km/h and 186.1 mph: the digits are floored, as `display_speed` gives them.
    let metric = HudState { speed: 83.2, use_mph: false, ..HudState::default() };
    let imperial = HudState { use_mph: true, ..metric.clone() };
    assert_eq!(digits(&metric), "299");
    assert_eq!(digits(&imperial), "186");
    assert_eq!(digits(&metric), metric.display_speed().to_string());
    assert_eq!(unit(SpeedUnits::Metric), "KM/H");
    assert_eq!(unit(SpeedUnits::Imperial), "MPH");
}

#[test]
fn a_charge_burns_while_its_part_is_used_and_shows_that_it_refills() {
    let settings = HudSettings::default();
    let car = |nos: f32, burning: bool| HudState {
        has_nos: true,
        nos,
        telemetry: HudTelemetry { nos_burning: burning, ..HudTelemetry::default() },
        ..HudState::default()
    };
    let mut memory = Memory::default();
    memory.step(&frame(&car(1.0, false), 0.0, settings), false);
    let rest = nitrous(&car(1.0, false), &memory.step(&frame(&car(1.0, false), 0.1, settings), false)).expect("a bar");
    assert!(rest.heat == 0.0 && !rest.refilling);
    let burning = car(0.5, true);
    let used = nitrous(&burning, &memory.step(&frame(&burning, 0.2, settings), false)).expect("a bar");
    assert!(used.heat > 0.0);
    memory.step(&frame(&car(0.5, false), 3.0, settings), false);
    let after = car(0.8, false);
    let refill = nitrous(&after, &memory.step(&frame(&after, 3.02, settings), false)).expect("a bar");
    assert!(refill.refilling && refill.heat == 0.0);
    assert!(nitrous(&HudState::default(), &memory.step(&frame(&after, 3.04, settings), false)).is_none(), "no part");
}

#[test]
fn the_two_charges_differ_by_more_than_their_colour() {
    let hud = HudState { has_nos: true, nos: 1.0, speedbreaker: 0.5, ..HudState::default() };
    let presented = Memory::default().step(&frame(&hud, 0.0, HudSettings::default()), false);
    let (ice, time) = (nitrous(&hud, &presented).expect("a bar"), speedbreaker(&hud, &presented));
    assert_ne!((ice.side, ice.sign), (time.side, time.sign));
    assert_ne!(ice.key, time.key);
}

#[test]
fn the_advanced_row_shows_only_the_values_the_game_has() {
    let base = HudState {
        rpm: 4213.0,
        telemetry: HudTelemetry { throttle: 0.78, lateral_g: -0.94, ..HudTelemetry::default() },
        ..HudState::default()
    };
    let texts = |fields: &[Field]| -> Vec<String> {
        fields
            .iter()
            .filter_map(|field| match field {
                Field::Text(text, _) => Some(text.clone()),
                Field::Tyres(_) => None,
            })
            .collect()
    };
    let plain = fields(&base);
    assert_eq!(texts(&plain), ["4210 rpm", "78%", "0.9 g"], "no boost without a turbo");
    assert!(!plain.iter().any(|field| matches!(field, Field::Tyres(_))), "no tyres without a known condition");

    let tires = [TireCondition::Sound, TireCondition::Punctured, TireCondition::Blown, TireCondition::Sound];
    let full = HudState {
        has_turbo: true,
        boost_psi: 12.44,
        condition: Some(VehicleCondition { tires, ..VehicleCondition::default() }),
        ..base
    };
    let all = fields(&full);
    assert_eq!(texts(&all), ["4210 rpm", "12.4 psi", "78%", "0.9 g"]);
    assert_eq!(all.last(), Some(&Field::Tyres(tires)), "the tyres close the row");
    assert_eq!(rpm_text(0.0), "0 rpm");
    assert_eq!((load_percent(1.4), load_percent(-0.2), load_percent(f32::NAN)), (100, 0, 0));
}

#[test]
fn a_charge_leaves_a_trail_and_tells_once_that_it_is_spent_and_that_it_is_full_again() {
    let settings = HudSettings::default();
    let mut memory = Memory::default();
    let mut at = |nos: f32, now: f32| {
        let hud = HudState { has_nos: true, nos, ..HudState::default() };
        memory.step(&frame(&hud, now, settings), false)
    };
    let start = at(1.0, 0.0);
    assert_eq!((start.nos_ready, start.nos_spent), (Moment::Past, Moment::Past), "a full car has nothing to tell");
    let less = at(0.6, 0.02);
    assert!(less.nos_trail > 0.9, "what was just burnt is still there");
    let spent = at(0.0, 0.04);
    assert_eq!(spent.nos_spent, Moment::Running(0.0));
    assert!(at(0.0, 0.1).nos_spent != Moment::Past);
    assert_eq!(at(0.0, 2.0).nos_spent, Moment::Past);
    for i in 0..90 {
        at(0.0, 2.1 + i as f32 / 100.0);
    }
    assert_eq!(at(0.5, 3.1).nos_trail, 0.5, "nothing trails behind a charge that fills");
    assert_eq!(at(1.0, 5.0).nos_ready, Moment::Running(0.0));
    assert_eq!(at(1.0, 9.0).nos_ready, Moment::Past);
    assert_eq!(at(0.99, 9.1).nos_ready, Moment::Past);
    assert_eq!(at(1.0, 9.2).nos_ready, Moment::Past, "a flicker at the top is not a refill");
}

#[test]
fn the_speedbreaker_comes_in_slices_and_the_nitrous_in_one() {
    let hud = HudState { has_nos: true, nos: 0.5, speedbreaker: 0.5, ..HudState::default() };
    let presented = Memory::default().step(&frame(&hud, 0.0, HudSettings::default()), false);
    let (ice, time) = (nitrous(&hud, &presented).expect("a bar"), speedbreaker(&hud, &presented));
    assert_eq!(ice.pieces(0.0, 0.5), [(0.0, 0.5)]);
    let half = time.pieces(0.0, 0.5);
    assert_eq!(half.len() as u32, SLICES / 2);
    assert!(half.windows(2).all(|two| two[0].1 < two[1].0), "a gap between two");
    let whole = time.pieces(0.0, 1.0);
    assert_eq!((whole[0].0, whole[whole.len() - 1].1), (0.0, 1.0), "from its foot to its top");
    assert!(time.pieces(0.4, 0.4).is_empty());
}
