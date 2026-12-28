//! The indicator switch and its relay.

use blackbox_roads::TurnSide;

use crate::scenes::world::StateHasher;

/// Once on, an indicator stays on at least this long, seconds: a tap on the stalk gives two or three flashes.
const SHORTEST: f32 = 1.3;
/// A lamp's filament needs this long to light up and to go dark, seconds.
const WARM_UP: f32 = 0.05;
const COOL_DOWN: f32 = 0.10;

/// What the driver switched on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::scenes::world::ai) enum Signal {
    Left,
    Right,
    Hazard,
}

impl Signal {
    /// The left and the right lamps, those of the signal at `level`.
    fn lamps(self, level: f32) -> [Option<f32>; 2] {
        match self {
            Self::Left => [Some(level), None],
            Self::Right => [None, Some(level)],
            Self::Hazard => [Some(level); 2],
        }
    }
}

impl From<TurnSide> for Signal {
    fn from(side: TurnSide) -> Self {
        match side {
            TurnSide::Left => Self::Left,
            TurnSide::Right => Self::Right,
        }
    }
}

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(in crate::scenes::world::ai) struct Indicator {
    on: Option<Signal>,
    wanted: Option<Signal>,
    /// Seconds since the relay started; every car's own clock, so no two flash together.
    since: f32,
    /// Shown lit all the time instead: a debug aid the drivers know nothing of.
    held: Option<Signal>,
}

impl Indicator {
    /// Nothing while it is off: the other drivers only see one that is on.
    pub fn hash_into(&self, hash: &mut StateHasher) {
        let Some(on) = self.on else { return };
        hash.u32(on as u32);
        hash.f32(self.since);
    }

    pub fn hold(&mut self, signal: Option<Signal>) {
        self.held = signal;
    }

    pub fn want(&mut self, signal: Option<Signal>) {
        self.wanted = signal;
    }

    /// The side the car signals, for the others to see.
    pub fn side(&self) -> Option<TurnSide> {
        match self.on? {
            Signal::Left => Some(TurnSide::Left),
            Signal::Right => Some(TurnSide::Right),
            Signal::Hazard => None,
        }
    }

    #[cfg(test)]
    pub fn shown(&self) -> Option<Signal> {
        self.on
    }

    pub fn step(&mut self, dt: f32, blink: f32) {
        self.since += dt;
        if self.wanted == self.on {
            return;
        }
        // Going off waits for the dark half of a flash; a new signal starts at once.
        let dark = self.since % blink >= blink * 0.5;
        if self.wanted.is_none() && (self.since < SHORTEST || !dark) {
            return;
        }
        self.on = self.wanted;
        self.since = 0.0;
    }

    /// How bright the left and the right lamps are, 0 to 1; `None` for a side that does not signal.
    pub fn levels(&self, blink: f32) -> [Option<f32>; 2] {
        if let Some(held) = self.held {
            return held.lamps(1.0);
        }
        let Some(on) = self.on else { return [None; 2] };
        let phase = self.since % blink;
        let level = match phase < blink * 0.5 {
            true => (phase / WARM_UP).min(1.0),
            false => 1.0 - ((phase - blink * 0.5) / COOL_DOWN).min(1.0),
        };
        on.lamps(level)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;
    const BLINK: f32 = 0.7;

    /// The starts of the flashes of the left lamp in `seconds`.
    fn flashes(indicator: &mut Indicator, seconds: f32) -> usize {
        let mut lit = false;
        let mut count = 0;
        for _ in 0..(seconds / DT) as usize {
            indicator.step(DT, BLINK);
            let now = indicator.levels(BLINK)[0].is_some_and(|level| level > 0.5);
            count += usize::from(now && !lit);
            lit = now;
        }
        count
    }

    #[test]
    fn a_held_lamp_stays_lit_and_the_other_drivers_do_not_see_it() {
        let mut indicator = Indicator::default();
        indicator.hold(Some(Signal::Right));
        for _ in 0..100 {
            indicator.step(DT, BLINK);
            assert_eq!(indicator.levels(BLINK), [None, Some(1.0)]);
        }
        assert_eq!(indicator.side(), None);
        indicator.hold(None);
        assert_eq!(indicator.levels(BLINK), [None; 2]);
    }

    #[test]
    fn it_flashes_on_one_side_at_a_natural_rate() {
        let mut indicator = Indicator::default();
        indicator.want(Some(Signal::Left));
        assert_eq!(flashes(&mut indicator, 7.0), 10);
        assert_eq!(indicator.levels(BLINK)[1], None);
        assert_eq!(indicator.side(), Some(TurnSide::Left));
    }

    #[test]
    fn a_short_signal_still_gives_two_flashes_and_then_stops() {
        let mut indicator = Indicator::default();
        indicator.want(Some(Signal::Left));
        indicator.step(DT, BLINK);
        indicator.want(None);
        assert_eq!(flashes(&mut indicator, 10.0), 2);
        assert_eq!(indicator.levels(BLINK), [None; 2]);
    }

    #[test]
    fn hazards_flash_both_sides_together_and_tell_no_side() {
        let mut indicator = Indicator::default();
        indicator.want(Some(Signal::Hazard));
        indicator.step(DT, BLINK);
        indicator.step(0.1, BLINK);
        assert_eq!(indicator.levels(BLINK), [Some(1.0); 2]);
        assert_eq!(indicator.side(), None);
    }
}
