//! Player drag transmission. See docs/specs/vehicle-input-induction-brakes.md and race-mode.md.
use super::{GEAR_FIRST, Powertrain, TickInput};
use crate::math::{FT_LB_TO_NM, ramp, rpm_to_rad, table};

const DURATION: f32 = 3.0;

/// The drag gearbox's verdict before it changes the gear and drops the revs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DragShift {
    Early,
    Good,
    Perfect,
    OverRev,
}

/// Live guidance and the result of the last upshift are separate during and after a shift.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragReadout {
    pub heat: f32,
    pub potential: Option<DragShift>,
    pub last: Option<DragShift>,
    /// Where the next gear's window lies on the rev counter; `None` in reverse, in neutral and in the top gear.
    pub window: Option<DragWindow>,
}

/// The revs from which a shift up counts as good and as perfect. The perfect part ends at the red line.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DragWindow {
    pub good: f32,
    pub perfect: f32,
}

#[derive(Clone, Copy, Debug, Default)]
pub(super) struct DragState {
    /// A computer driver has the open rev range but no shift score and no heat.
    computer: bool,
    bonus: f32,
    seconds: f32,
    heat: f32,
    over_rev: bool,
    heat_paused: bool,
    first_has_grip: bool,
    last: Option<DragShift>,
    count: u32,
}

impl Powertrain {
    pub(crate) fn set_drag(&mut self, human_drag: bool) {
        self.drag = human_drag.then(DragState::default);
    }

    /// The drag engine of a computer driver. Repeated calls keep the running state.
    pub(crate) fn set_computer_drag(&mut self, active: bool) {
        if active != self.drag.is_some_and(|d| d.computer) {
            self.drag = active.then(|| DragState { computer: true, ..Default::default() });
        }
    }

    pub(super) fn reset_drag(&mut self) {
        self.drag = self.drag.map(|d| DragState { computer: d.computer, ..Default::default() });
    }

    fn scored_drag(&self) -> Option<DragState> {
        self.drag.filter(|d| !d.computer)
    }

    pub(crate) fn pause_drag_heat(&mut self, pause: bool) {
        if let Some(state) = self.drag.as_mut() {
            state.heat_paused = pause;
        }
    }

    /// The last shift decision (retained for the HUD) and number of successful shifts.
    pub fn drag_shifts(&self) -> Option<(bool, u32)> {
        self.scored_drag().map(|d| (d.last == Some(DragShift::Perfect), d.count))
    }

    pub fn drag_heat(&self) -> f32 {
        self.drag.map_or(0.0, |d| d.heat)
    }

    pub fn drag_blown(&self) -> bool {
        self.drag_heat() >= 1.0
    }

    pub fn shift_boost(&self) -> f32 {
        match self.drag {
            Some(d) if !self.shifting() => 1.0 + d.bonus * d.seconds / DURATION,
            _ => 1.0,
        }
    }

    /// The window on the rev counter for a shift from the current gear to `next`.
    fn window_to(&self, next: usize) -> Option<DragWindow> {
        if self.gear < GEAR_FIRST || next <= self.gear || next > self.top_gear() {
            return None;
        }
        let point = self.shift_points.up.get(self.gear).copied().filter(|&point| point > 0.0)?;
        // The new gear determines the width of the window, the current one its centre.
        let width = self.trans.optimal_shift * self.trans.ratio(next);
        Some(DragWindow { good: point - 1.5 * width, perfect: point - width })
    }

    /// What a shift to `next` would count as now, and where the perfect part of its window starts.
    fn drag_window(&self, next: usize) -> Option<(DragShift, f32)> {
        let d = self.scored_drag()?;
        if self.staging
            || self.shift_timer > 0.0
            || self.gear < GEAR_FIRST
            || next <= self.gear
            || next > self.top_gear()
        {
            return None;
        }
        self.shift_points.up.get(self.gear)?;
        let slips = self.gear == GEAR_FIRST && !d.first_has_grip;
        let Some(window) = self.window_to(next).filter(|_| !slips) else { return Some((DragShift::Early, 0.0)) };
        let verdict = match self.rpm_display {
            rpm if rpm >= self.engine.red_line => DragShift::OverRev,
            rpm if rpm >= window.perfect => DragShift::Perfect,
            rpm if rpm >= window.good => DragShift::Good,
            _ => DragShift::Early,
        };
        Some((verdict, window.perfect))
    }

    pub fn drag_readout(&self) -> Option<DragReadout> {
        let d = self.scored_drag()?;
        Some(DragReadout {
            heat: d.heat,
            potential: self.drag_window(self.gear + 1).map(|(shift, _)| shift),
            last: d.last,
            window: self.window_to(self.gear + 1),
        })
    }

    /// Use the normal display and grip samples from the completed tick before the shift.
    pub(super) fn record_drag_shift(&mut self, next: usize) {
        let window = self.drag_window(next);
        let Some(d) = &mut self.drag else { return };
        d.seconds = 0.0;
        d.bonus = 0.0;
        d.last = window.map(|(shift, _)| shift);
        if let Some((DragShift::Perfect, from)) = window {
            let score = 1.0 - 0.5 * ramp(self.rpm_display, from, self.engine.red_line);
            d.bonus = 0.75 * score;
            d.seconds = DURATION;
            d.count = d.count.saturating_add(1);
        }
    }

    pub(super) fn tick_drag(&mut self, input: &TickInput<'_>) {
        let Some(d) = self.drag.as_mut().filter(|d| !d.computer) else { return };
        d.first_has_grip = input.grounded.iter().all(|&down| down) && input.max_wheel_slip < 4.0;
        if !self.staging && !d.heat_paused && d.heat < 1.0 && !(self.gear == GEAR_FIRST && d.seconds > 0.0) {
            let rate = if d.over_rev { 0.45 } else { -0.1 };
            d.heat = (d.heat + rate * input.dt).clamp(0.0, 1.0);
        }
        d.over_rev = self.rpm_display > self.engine.red_line;
        if self.shift_timer <= 0.0 {
            d.seconds = (d.seconds - input.dt).max(0.0);
        }
    }

    pub(in crate::drivetrain) fn drag_rev_limit_rad(&self) -> f32 {
        if self.drag.is_some() && !self.staging {
            return rpm_to_rad(self.engine.max_rpm.max(self.engine.red_line));
        }
        self.engine.rev_limit_rad()
    }

    pub(in crate::drivetrain) fn drag_torque(&self, rpm: f32) -> f32 {
        let Some(d) = self.drag else { return self.engine.torque_nm(rpm) };
        let engine = &self.engine;
        let ordinary = if !self.staging && rpm > engine.red_line && engine.torque.len() > 1 {
            table(&engine.torque, engine.idle, engine.max_rpm, rpm) * FT_LB_TO_NM
        } else {
            engine.torque_nm(rpm)
        };
        let torque = ordinary * self.shift_boost();
        if self.gear > GEAR_FIRST && torque > 0.0 {
            return torque * (1.0 - 0.75 * ramp(d.heat, 0.0, 0.6));
        }
        torque
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        drivetrain::tests::{engine, trans},
        induction::InductionSpec,
        nos::NosSpec,
    };

    fn rated() -> Powertrain {
        let mut gearbox = trans();
        gearbox.optimal_shift = 200.0;
        let mut p = Powertrain::new(engine(), gearbox, InductionSpec::default(), NosSpec::default(), 0.33);
        p.set_drag(true);
        p.shift_points.up[GEAR_FIRST] = 6700.0;
        p.rpm_display = 6700.0 - 200.0 * p.trans.ratio(GEAR_FIRST + 1);
        p
    }

    #[test]
    fn a_computer_driver_gets_the_open_rev_range_without_score_or_heat() {
        let mut p = rated();
        p.set_drag(false);
        let limited = p.drag_rev_limit_rad();
        p.set_computer_drag(true);
        assert_eq!(p.drag_rev_limit_rad(), rpm_to_rad(p.engine.max_rpm));
        assert!(p.drag_rev_limit_rad() > limited);
        p.staging = true;
        assert_eq!(p.drag_rev_limit_rad(), limited);
        p.staging = false;
        p.record_drag_shift(GEAR_FIRST + 1);
        p.rpm_display = p.engine.red_line + 500.0;
        for _ in 0..600 {
            step(&mut p, 0.01, 0.0);
            p.rpm_display = p.engine.red_line + 500.0;
        }
        assert_eq!((p.shift_boost(), p.drag_heat(), p.drag_blown()), (1.0, 0.0, false));
        assert_eq!((p.drag_shifts(), p.drag_readout()), (None, None));
        p.set_computer_drag(false);
        assert_eq!(p.drag_rev_limit_rad(), limited);
    }

    #[test]
    fn drag_lights_and_latched_verdict_share_the_bonus_window() {
        let mut p = rated();
        let lower = p.rpm_display;
        let width = 6700.0 - lower;
        assert_eq!(p.drag_readout().unwrap().potential, Some(DragShift::Early));
        step(&mut p, 0.01, 0.0);
        for (rpm, expected) in [
            (lower - 0.6 * width, DragShift::Early),
            (lower - 0.25 * width, DragShift::Good),
            (lower, DragShift::Perfect),
            (p.engine.red_line, DragShift::OverRev),
        ] {
            p.rpm_display = rpm;
            assert_eq!(p.drag_readout().unwrap().potential, Some(expected));
            p.record_drag_shift(GEAR_FIRST + 1);
            assert_eq!(p.drag_readout().unwrap().last, Some(expected));
            assert_eq!(p.shift_boost() > 1.0, expected == DragShift::Perfect);
        }
        let window = p.drag_readout().unwrap().window.expect("a gear follows");
        assert!((window.perfect - lower).abs() < 0.01 && (window.good - (lower - 0.5 * width)).abs() < 0.01);
        p.staging = true;
        assert_eq!(p.drag_readout().unwrap().potential, None);
    }

    fn step(p: &mut Powertrain, dt: f32, slip: f32) {
        p.tick_drag(&TickInput {
            dt,
            gas: 1.0,
            nos_held: false,
            can_recharge_nos: true,
            blown: false,
            automatic: false,
            speed: 20.0,
            wheel_av: &mut [0.0; 4],
            grounded: [true; 4],
            drifting: false,
            drive_slip: 0.0,
            max_wheel_slip: slip,
            induction_tuning: 0.0,
            nos_tuning: 0.0,
            clutch_pedal: None,
        });
    }

    #[test]
    fn shift_at_the_window_start_gives_full_bonus_only_after_the_gear_engages() {
        let mut p = rated();
        step(&mut p, 0.01, 3.999);
        assert!(p.shift(GEAR_FIRST + 1));
        assert_eq!(p.drag_shifts(), Some((true, 1)));
        assert_eq!(p.shift_boost(), 1.0);
        step(&mut p, 0.1, 0.0);
        p.shift_timer = 0.0;
        assert_eq!(p.shift_boost(), 1.75);
        step(&mut p, 1.5, 0.0);
        assert_eq!(p.shift_boost(), 1.375);
        step(&mut p, 1.5, 0.0);
        assert_eq!(p.shift_boost(), 1.0);
        assert!(p.shift(GEAR_FIRST));
        assert_eq!(p.drag_shifts(), Some((false, 1)));
        p.reset();
        assert_eq!(p.drag_shifts(), Some((false, 0)));
        p.set_drag(false);
        assert_eq!(p.drag_shifts(), None);
    }

    #[test]
    fn a_missed_early_or_slipping_shift_never_gets_a_bonus() {
        for (rpm, slip) in [(7000.0, 0.0), (6259.0, 0.0), (6260.0, 4.0)] {
            let mut p = rated();
            p.rpm_display = rpm;
            step(&mut p, 0.01, slip);
            assert!(p.shift(GEAR_FIRST + 1));
            assert_eq!(p.drag_shifts(), Some((false, 0)));
        }
    }

    #[test]
    fn heat_uses_previous_over_rev_and_stops_at_failure_or_during_speedbreaker() {
        let mut p = rated();
        p.rpm_display = 7200.0;
        p.staging = true;
        assert_eq!(p.drag_rev_limit_rad(), p.engine.rev_limit_rad());
        step(&mut p, 1.0, 0.0);
        assert_eq!(p.drag_heat(), 0.0);
        p.staging = false;
        assert!(p.drag_rev_limit_rad() > p.engine.rev_limit_rad());
        step(&mut p, 1.0, 0.0);
        assert_eq!(p.drag_heat(), 0.45);
        p.pause_drag_heat(true);
        step(&mut p, 1.0, 0.0);
        assert_eq!(p.drag_heat(), 0.45);
        p.pause_drag_heat(false);
        let full = p.engine.torque_nm(5000.0);
        assert_eq!(p.drag_torque(5000.0), full);
        p.gear += 1;
        assert!(p.drag_torque(5000.0) < full);
        step(&mut p, 2.0, 0.0);
        assert!(p.drag_blown());
        p.rpm_display = 2000.0;
        step(&mut p, 2.0, 0.0);
        assert!(p.drag_blown());
        p.set_drag(false);
        assert_eq!(p.drag_torque(5000.0), full);
        assert!(!p.drag_blown());
    }
}
