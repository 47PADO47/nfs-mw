//! Human race staging and GO, from docs/specs/player-launch.md.

use blackbox_vehicle::{LaunchConfig, StraightLineConfig};

use super::CarSim;

impl CarSim {
    pub(in crate::scenes::world::drive) fn render_engine_sample(&self) -> [f32; 3] {
        let power = self.vehicle.powertrain();
        [power.rpm_display(), power.throttle(), power.induction.boost]
    }

    #[cfg(test)]
    pub(in crate::scenes::world) fn drag_diagnostics(&self) -> String {
        let p = self.vehicle.powertrain();
        format!(
            "rpm={} shift={:?} drag={:?} bonus={} heat={} optimal={} ratios={:?}",
            p.rpm_display(),
            p.shift_points().up,
            p.drag_shifts(),
            p.shift_boost(),
            p.drag_heat(),
            self.vehicle.spec().transmission.optimal_shift,
            self.vehicle.spec().transmission.gear_ratio
        )
    }

    pub(in crate::scenes::world) fn drag_shifts(&self) -> Option<(bool, u32)> {
        self.vehicle.powertrain().drag_shifts()
    }

    /// The drag outcome holds both brakes while the body continues to coast through the shot.
    pub(in crate::scenes::world) fn disable_for_drag_loss(&mut self, disabled: bool) {
        self.vehicle.disabled = disabled;
    }

    pub(in crate::scenes::world::drive) fn sabotage_engine(&mut self, secs: f32) {
        self.vehicle.sabotage_engine(secs);
    }

    pub(in crate::scenes::world::drive) fn repair_engine(&mut self) {
        self.vehicle.repair_engine();
    }

    pub(in crate::scenes::world) fn drag_blown(&self) -> bool {
        self.vehicle.powertrain().drag_blown()
    }

    /// Begins the authored roll from the car's staged, road-aligned pose.
    pub(in crate::scenes::world) fn roll_from_grid(&mut self, speed: f32) {
        let position = self.vehicle.position();
        let orientation = self.vehicle.body().orientation;
        self.vehicle.place_moving(position, orientation, speed);
    }

    pub(in crate::scenes::world::drive) fn staged_launch_band(&self) -> Option<(f32, f32)> {
        self.vehicle.staged_launch_band()
    }

    /// Called after a human car is placed, including restarts and resets. AI stays unconfigured.
    pub(in crate::scenes::world::drive) fn configure_player_launch(&mut self, cancel_on_shift: bool) {
        self.vehicle.set_drag_shifts(cancel_on_shift);
        self.set_drag_chassis(cancel_on_shift);
        self.vehicle.set_launch_config(Some(LaunchConfig {
            band_fraction: 0.25,
            redline_margin: 500.0,
            duration: 4.5,
            speed_cutoff: 26.8218,
            traction_gain: 0.25,
            staging_traction_scale: 0.25,
            cancel_on_shift,
        }));
    }

    /// Every car of a drag race, driven by a person or not (`docs/specs/drag-chassis.md`).
    pub(in crate::scenes::world) fn set_drag_chassis(&mut self, drag: bool) {
        self.vehicle.set_straight_line(drag.then_some(StraightLineConfig {
            lateral_grip: 3.0,
            traction: 1.1,
            min_downforce: 1.5,
            yaw_assist: 0.1,
            yaw_torque: 1.6,
        }));
    }

    /// A computer racer has the same drag chassis and engine; shift scores and heat belong to a person.
    pub(in crate::scenes::world) fn set_computer_drag(&mut self, drag: bool) {
        self.set_drag_chassis(drag);
        self.vehicle.set_computer_drag(drag);
    }

    pub(in crate::scenes::world) fn set_race_staging(&mut self, held: bool) {
        self.vehicle.set_staging(held);
    }

    pub(in crate::scenes::world::drive) fn launch_from_grid(&mut self) -> bool {
        let launched = self.vehicle.launch();
        self.vehicle.set_staging(false);
        launched
    }
}
