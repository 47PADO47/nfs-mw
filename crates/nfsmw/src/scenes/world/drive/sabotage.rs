//! The engine breakdown of the scripted chase (`docs/specs/engine-sabotage.md`).

use super::Drive;

impl Drive {
    /// The engine stumbles for `secs` seconds and then gives out.
    pub fn sabotage_engine(&mut self, secs: f32) {
        if let Some(sim) = self.sim_mut() {
            sim.sabotage_engine(secs);
        }
    }

    /// Lets a sabotaged engine run as it should again.
    pub fn repair_engine(&mut self) {
        if let Some(sim) = self.sim_mut() {
            sim.repair_engine();
        }
    }
}
