//! Transmission data, gear ids, shift logic, differentials and the torque loop that couples the engine to
//! the wheels. Spec: `docs/specs/vehicle-engine-drivetrain.md`.

mod diff;
mod gearbox;
mod launch;
mod output;
mod powertrain;
mod shift_light;
mod spec;
mod split;
mod torque_loop;
mod wheels;

pub use diff::calc_split;
pub use gearbox::{ShiftPoints, ShiftPotential};
pub use powertrain::{DragReadout, DragShift, DragWindow, Powertrain, TickInput};
pub use spec::{GEAR_FIRST, GEAR_NEUTRAL, GEAR_REVERSE, TransmissionSpec};
pub use split::split_drive_torque;
pub use wheels::{DrivenAxles, driven_speeds, write_back};

#[cfg(test)]
mod countdown_tests;
#[cfg(test)]
mod launch_tests;
#[cfg(test)]
mod parity_tests;
#[cfg(test)]
mod tests;
