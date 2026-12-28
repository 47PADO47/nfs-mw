//! What the readout shows.

#[derive(Debug, Clone, Copy, Default)]
pub struct Telemetry {
    /// Speed along the car in metres per second (negative in reverse).
    pub speed_mps: f32,
    pub rpm: f32,
    /// -1 reverse, 0 neutral, 1.. forward gears.
    pub gear: i32,
    /// Nitrous tank, 0..1.
    pub nos: f32,
    /// The nitrous is burning (held, in gear, on the throttle, fast enough), not just asked for.
    pub nos_burning: bool,
    /// The car has a nitrous system.
    pub has_nos: bool,
    pub wheels_on_ground: usize,
    /// The engine's red line, rpm.
    pub red_line: f32,
    /// The engine's `MAX_RPM`: it picks the tachometer's scale.
    pub max_rpm: f32,
    /// The engine's idle speed, rpm.
    pub idle: f32,
    /// A gear change is in progress.
    pub shifting: bool,
    /// The gearbox wants the next gear (the shift light).
    pub shift_up: bool,
    /// The car has forced induction (a turbo or a supercharger).
    pub has_induction: bool,
    /// The boost gauge, psi.
    pub boost_psi: f32,
}

impl Telemetry {
    /// The nitrous as the high-speed effects (blur, field-of-view kick) see it: 1 while it burns, else 0. A full
    /// tank that is not burning adds nothing.
    pub fn nitrous_burn(&self) -> f32 {
        match self.has_nos && self.nos_burning {
            true => 1.0,
            false => 0.0,
        }
    }

    /// Visual estimate of hot exhaust flow. Never used to trigger fuel or sound events.
    pub fn exhaust_load(&self, throttle: f32) -> f32 {
        if self.shifting {
            return 0.0;
        }
        let revs = match self.red_line > self.idle {
            true => ((self.rpm - self.idle) / (self.red_line - self.idle)).clamp(0.0, 1.0),
            false => 0.75,
        };
        let boost = f32::from(self.has_induction) * (self.boost_psi / 16.0).clamp(0.0, 1.0);
        throttle.clamp(0.0, 1.0) * (0.32 + 0.68 * revs + 0.32 * boost)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exhaust_load_uses_engine_range_and_only_positive_installed_boost() {
        let mut t = Telemetry { idle: 1000.0, red_line: 7000.0, rpm: 4000.0, boost_psi: 16.0, ..Default::default() };
        let mid = t.exhaust_load(1.0);
        t.has_induction = true;
        assert!(t.exhaust_load(1.0) > mid);
        assert_eq!(t.exhaust_load(0.0), 0.0);
        t.boost_psi = -8.0;
        assert_eq!(t.exhaust_load(1.0), mid);
        t.rpm = 7000.0;
        assert!(t.exhaust_load(1.0) > mid);
        t.shifting = true;
        assert_eq!(t.exhaust_load(1.0), 0.0);
    }
}
