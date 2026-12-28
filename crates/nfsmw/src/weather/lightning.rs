//! Lightning of a storm: when it strikes, how it flickers, and the shape of a bolt (`docs/lightning.md`). An addition;
//! the original has thunder only.
use glam::Vec3;

/// Sound covers a kilometre in about three seconds.
const SOUND: f32 = 340.0;
/// Rain above which a storm is on.
const STORM: f32 = 0.5;
/// Bright flashes start at least this far apart, whatever chance says.
const LEAST_GAP: f32 = 4.0;
/// The strokes of one strike are at least this far apart.
const LEAST_PULSE: f32 = 0.34;
/// Strikes nearer than this use the close recordings.
const CLOSE: f32 = 1300.0;
/// Where the bolt leaves the cloud, metres above its foot.
pub const BASE: f32 = 900.0;
/// The light of a strike is over after this long.
const SHOWN: f32 = 2.0;

/// Whether this much rain, 0 to 1, is a storm.
pub fn storms(rain: f32) -> bool {
    rain > STORM
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Pulse {
    at: f32,
    strength: f32,
    fade: f32,
}

/// One path of a bolt, from the cloud down, as offsets from the bolt's foot in metres.
#[derive(Clone, Debug)]
pub struct Channel {
    pub points: Vec<Vec3>,
    /// The width against the trunk.
    pub width: f32,
}

/// One discharge: where it is, its return strokes, and the bolt when it leaves the cloud.
#[derive(Clone, Debug)]
pub struct Strike {
    /// Level direction from the camera, and how far.
    pub direction: Vec3,
    pub distance: f32,
    /// The bolt: its trunk and then its forks. Empty when the discharge stays inside the cloud.
    pub bolt: Vec<Channel>,
    pulses: Vec<Pulse>,
    age: f32,
    heard: bool,
}

impl Strike {
    /// The brightness now, 0 to 1.
    pub fn level(&self, calm: bool) -> f32 {
        if calm {
            // One slow swell instead of the flicker.
            let t = self.age / 0.9;
            return if t < 1.0 { 0.3 * self.reach() * (std::f32::consts::PI * t).sin() } else { 0.0 };
        }
        let lit = |pulse: &Pulse| match self.age - pulse.at {
            since if since < 0.0 => 0.0,
            since => pulse.strength * (-since / pulse.fade).exp(),
        };
        (self.pulses.iter().map(lit).fold(0.0, f32::max) * self.reach()).min(1.0)
    }

    /// Far strikes light less of the scene.
    fn reach(&self) -> f32 {
        (1.15 - self.distance / 7000.0).clamp(0.25, 1.0)
    }
}

/// Thunder that is due: whether it is a near one, and its loudness.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Thunder {
    pub cloud: Vec3,
    pub close: bool,
    pub gain: f32,
}

#[derive(Clone, Debug)]
pub struct Lightning {
    strikes: Vec<Strike>,
    wait: f32,
    random: u32,
}

impl Default for Lightning {
    fn default() -> Self {
        Self { strikes: Vec::new(), wait: 6.0, random: 0x5EED_1224 }
    }
}

impl Lightning {
    pub fn clear(&mut self) {
        self.strikes.clear();
    }

    /// The strikes that may still light something.
    pub fn shown(&self) -> impl Iterator<Item = &Strike> {
        self.strikes.iter().filter(|strike| strike.age < SHOWN)
    }

    /// `storm` is the rain, 0 to 1. Returns thunder that reaches the listener in this step.
    pub fn step(&mut self, storm: f32, forward: Vec3, dt: f32) -> Option<Thunder> {
        if !dt.is_finite() || dt <= 0.0 {
            return None;
        }
        let mut thunder = None;
        self.strikes.retain_mut(|strike| {
            strike.age += dt;
            if !strike.heard && strike.age * SOUND >= strike.distance {
                strike.heard = true;
                let gain = (1.0 - strike.distance / 9000.0).clamp(0.3, 1.0);
                thunder = Some(Thunder {
                    cloud: strike.direction * strike.distance + Vec3::Z * BASE,
                    close: strike.distance < CLOSE,
                    gain,
                });
            }
            !strike.heard || strike.age < SHOWN
        });
        if !storms(storm) {
            return thunder;
        }
        let force = ((storm - STORM) / (1.0 - STORM)).min(1.0);
        self.wait -= dt * (0.15 + 0.85 * force * force);
        if self.wait <= 0.0 {
            self.strike(forward);
        }
        thunder
    }

    /// Strike now, somewhere around a viewer who looks `forward`.
    pub fn strike(&mut self, forward: Vec3) {
        // Exponential gaps cluster and pause like the real thing.
        self.wait = LEAST_GAP + (-(1.0 - self.random()).ln() * 11.0).min(40.0);
        let near = self.random();
        let distance = 500.0 + 5500.0 * near * near.sqrt();
        // Mostly where the driver looks, or it is only ever a flicker.
        let around = match self.random() < 0.6 {
            true => 1.1,
            false => std::f32::consts::TAU,
        };
        let turn = (self.random() - 0.5) * around;
        let bolt = self.random() < 0.55;
        self.discharge(forward, turn, distance, bolt);
    }

    /// A strike with a bolt straight ahead, for tests and pictures.
    pub fn strike_ahead(&mut self, forward: Vec3) {
        self.wait = self.wait.max(LEAST_GAP);
        self.discharge(forward, 0.12, 1500.0, true);
    }

    fn discharge(&mut self, forward: Vec3, turn: f32, distance: f32, visible: bool) {
        let angle = forward.y.atan2(forward.x) + turn;
        let direction = Vec3::new(angle.cos(), angle.sin(), 0.0);
        let count = 1 + (self.random() * 3.0) as usize;
        let mut at = 0.0;
        let pulses = (0..count)
            .map(|index| {
                let strength = match index {
                    0 => 1.0,
                    _ => 0.45 + 0.4 * self.random(),
                };
                let pulse = Pulse { at, strength, fade: 0.07 + 0.10 * self.random() };
                // Under three flashes a second, the limit for photosensitive viewers.
                at += LEAST_PULSE + 0.12 * self.random();
                pulse
            })
            .collect();
        let bolt = match visible {
            true => self.bolt(),
            false => Vec::new(),
        };
        self.strikes.push(Strike { direction, distance, bolt, pulses, age: 0.0, heard: false });
    }

    /// A channel split in halves with ever smaller sideways steps, with a few forks that die out.
    fn bolt(&mut self) -> Vec<Channel> {
        let lean = Vec3::new(self.random() - 0.5, self.random() - 0.5, 0.0) * BASE * 0.7;
        let trunk = self.channel(lean + Vec3::Z * BASE, Vec3::ZERO, 6);
        let mut out = vec![Channel { points: trunk.clone(), width: 1.0 }];
        for _ in 0..2 + (self.random() * 4.0) as usize {
            let start = 2 + (self.random() * trunk.len() as f32 * 0.65) as usize;
            let from = trunk[start.min(trunk.len() - 1)];
            let side = Vec3::new(self.random() - 0.5, self.random() - 0.5, -0.45 - 0.4 * self.random());
            let to = from + side * from.z * (0.5 + 0.4 * self.random());
            out.push(Channel { points: self.channel(from, to, 4), width: 0.45 });
        }
        out
    }

    fn channel(&mut self, from: Vec3, to: Vec3, halvings: usize) -> Vec<Vec3> {
        let mut points = vec![from, to];
        for _ in 0..halvings {
            let mut finer = Vec::with_capacity(points.len() * 2);
            for ends in points.windows(2) {
                let step = ends[0].distance(ends[1]) * 0.30;
                let off = Vec3::new(self.random() - 0.5, self.random() - 0.5, (self.random() - 0.5) * 0.5) * step;
                finer.extend([ends[0], (ends[0] + ends[1]) * 0.5 + off]);
            }
            finer.push(to);
            points = finer;
        }
        points
    }

    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DT: f32 = 1.0 / 60.0;

    fn storm(seconds: f32, rain: f32, mut each: impl FnMut(&Lightning, Option<Thunder>, f32)) {
        let mut lightning = Lightning::default();
        for frame in 0..(seconds / DT) as usize {
            let thunder = lightning.step(rain, Vec3::X, DT);
            each(&lightning, thunder, frame as f32 * DT);
        }
    }

    #[test]
    fn a_storm_strikes_now_and_then_and_every_strike_thunders() {
        let (mut starts, mut thunders, mut last) = (Vec::new(), 0, 0);
        storm(900.0, 1.0, |lightning, thunder, now| {
            let count = lightning.strikes.iter().filter(|strike| strike.age == 0.0).count();
            if count > last {
                starts.push(now);
            }
            last = count;
            thunders += usize::from(thunder.is_some());
        });
        assert!((30..120).contains(&starts.len()), "{}", starts.len());
        assert!(starts.len() - thunders <= 2, "{} strikes, {thunders} thunders", starts.len());
        let gaps: Vec<_> = starts.windows(2).map(|pair| pair[1] - pair[0]).collect();
        assert!(gaps.iter().all(|gap| *gap > LEAST_GAP - 0.1));
        assert!(gaps.iter().any(|gap| *gap < 8.0) && gaps.iter().any(|gap| *gap > 20.0), "{gaps:?}");
    }

    #[test]
    fn light_rain_has_no_lightning() {
        storm(600.0, STORM - 0.05, |lightning, _, _| assert!(lightning.strikes.is_empty()));
    }

    #[test]
    fn thunder_follows_by_distance() {
        let mut lightning = Lightning::default();
        lightning.discharge(Vec3::X, 0.0, 3400.0, false);
        let mut heard = None;
        for frame in 0..1200 {
            if let Some(thunder) = lightning.step(0.0, Vec3::X, DT) {
                heard = Some((frame as f32 * DT, thunder));
            }
        }
        let (at, thunder) = heard.expect("thunder");
        assert!((at - 10.0).abs() < 0.1, "{at}");
        assert!(!thunder.close);
        assert!(lightning.strikes.is_empty());
    }

    #[test]
    fn a_strike_flashes_less_than_three_times_a_second_and_reduced_flashes_swell_once() {
        let mut lightning = Lightning::default();
        for _ in 0..200 {
            lightning.strike(Vec3::X);
        }
        for strike in &mut lightning.strikes {
            assert!(strike.pulses.windows(2).all(|pair| pair[1].at - pair[0].at > 1.0 / 3.0));
            let (mut highest, mut fastest, mut before) = (0.0_f32, 0.0_f32, strike.level(true));
            for _ in 0..120 {
                strike.age += DT;
                let level = strike.level(true);
                highest = highest.max(level);
                fastest = fastest.max((level - before).abs());
                before = level;
            }
            assert!(highest <= 0.31 && fastest < 0.02, "{highest} {fastest}");
        }
    }

    #[test]
    fn a_bolt_runs_from_the_cloud_to_the_ground() {
        let mut lightning = Lightning::default();
        lightning.strike_ahead(Vec3::Y);
        let strike = lightning.shown().next().unwrap();
        assert!(strike.direction.y > 0.9);
        let trunk = &strike.bolt[0].points;
        assert_eq!((trunk[0].z, *trunk.last().unwrap()), (BASE, Vec3::ZERO));
        assert!(strike.bolt.len() >= 3);
        assert!(strike.bolt.iter().flat_map(|channel| &channel.points).all(|point| point.is_finite()));
    }
}
