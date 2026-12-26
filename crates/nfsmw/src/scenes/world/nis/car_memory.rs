//! What the world remembers of each linked car between the frames of a scene: the ground it last stood on, so a frame
//! whose probe finds none keeps the car where it was instead of dropping it to its clip height; and where it stood and
//! how far its wheels had turned, so the wheels roll with the distance the scene moves the car.

use glam::Vec3;

use super::cars::Target;

/// How far above a car's clip position its ground is looked for: enough for a kerb or a bump of the clip, not for the
/// bridge over the road. And how far below.
const GROUND_ABOVE: f32 = 3.0;
const GROUND_BELOW: f32 = 20.0;
/// A car that moves farther than this in one frame was cut to another place: its wheels do not roll over the jump.
const CUT_JUMP: f32 = 5.0;

/// Where a car stood last frame and how far its wheels had turned (radians, the model's wheel order).
#[derive(Debug, Clone, Copy)]
struct Rolling {
    target: Target,
    at: Vec3,
    forward: Vec3,
    airborne: Option<f32>,
    spin: [f32; 4],
}

/// The playing scene's memory of its cars.
#[derive(Debug, Default)]
pub struct CarMemory {
    grounds: Vec<(Target, Vec3)>,
    rolling: Vec<Rolling>,
    /// The scene time of the last frame.
    clock: Option<f32>,
    /// The cars' channel motion, and the cars that coast after a detach (`coast.rs`).
    pub coasts: super::coast::Coasts,
    pub(super) crash: super::opening_crash::OpeningCrash,
    /// The repairs the scene asked for that the world has made, per car.
    repairs: Vec<(Target, u32)>,
    /// The placed car the camera's car-space keys follow (`docs/specs/nis-player-2.md` section 10.3).
    pub(super) camera_car: Option<super::cars::CarSpot>,
    pub(super) camera_motion: super::camera_motion::Motion,
    /// The camera's shot now (its first key) and that car's rotation as the shot began.
    pub(super) shot_car: Option<(usize, glam::Quat)>,
}

impl CarMemory {
    /// The velocity on the active shot, before roll records the new position. A cut cannot skid.
    pub(super) fn velocity(&self, target: Target, spot: super::cars::CarSpot, dt: f32) -> Option<(Vec3, f32)> {
        let last = self.rolling.iter().find(|r| r.target == target)?;
        let delta = spot.position - last.at;
        if dt <= 0.0 || delta.length() > CUT_JUMP {
            return None;
        }
        let forward = (spot.rotation * Vec3::X).truncate();
        let old = last.forward.truncate();
        let turn = old.perp_dot(forward).atan2(old.dot(forward));
        Some((delta / dt, turn / dt))
    }

    pub(super) fn airborne(&self, target: Target) -> bool {
        self.rolling.iter().any(|r| r.target == target && r.airborne.is_some())
    }

    /// The two opening racers retain vertical momentum as the road falls away.
    /// The observed acceleration includes gravity and the chase's aerodynamic load.
    pub(super) fn opening_crest(&mut self, target: Target, at: &mut Vec3, attached: bool, dt: f32) -> bool {
        const FALL: f32 = 23.5;
        let Some(last) = self.rolling.iter_mut().find(|r| r.target == target) else { return false };
        let delta = (*at - last.at).truncate();
        if !attached || delta.length() > CUT_JUMP {
            last.airborne = None;
            return false;
        }
        if dt <= 0.0 {
            if last.airborne.is_some() {
                at.z = last.at.z;
                return true;
            }
            return false;
        }
        let speed = delta.length() / dt;
        if speed > 120.0 {
            last.airborne = None;
            return false;
        }
        let vz = match last.airborne {
            Some(vz) => vz,
            None => {
                let forward = last.forward.truncate();
                let climb = delta.dot(forward) * last.forward.z / (dt * forward.length_squared().max(0.01));
                // Ignore small road seams and vertical discontinuities between decks.
                if climb < 5.0 || climb > speed * 0.25 {
                    return false;
                }
                climb
            }
        };
        let height = last.at.z + dt * (vz - 0.5 * FALL * dt);
        if height <= at.z || height - at.z > GROUND_ABOVE {
            last.airborne = None;
            return false;
        }
        at.z = height;
        last.airborne = Some(vz - FALL * dt);
        true
    }

    /// Adds only the authored burnout travel to driven wheels, keeping it across frames.
    pub fn burnout(&mut self, target: Target, travel: f32, radii: [f32; 4], driven: [bool; 4]) -> Option<[f32; 4]> {
        let rolling = self.rolling.iter_mut().find(|r| r.target == target)?;
        for i in 0..4 {
            if driven[i] {
                rolling.spin[i] += travel / radii[i].max(0.05);
            }
        }
        Some(rolling.spin)
    }

    /// The ground `target` last stood on in this scene.
    pub fn ground(&self, target: Target, at: Vec3) -> Option<f32> {
        self.grounds
            .iter()
            .find(|(t, p)| *t == target && p.truncate().distance(at.truncate()) <= CUT_JUMP)
            .map(|(_, p)| p.z)
    }

    pub fn set_ground(&mut self, target: Target, point: Vec3) {
        match self.grounds.iter_mut().find(|(t, _)| *t == target) {
            Some(entry) => entry.1 = point,
            None => self.grounds.push((target, point)),
        }
    }
}

impl CarMemory {
    /// How far the wheels of `target` have turned with the car at `at` (render space) facing `forward` this frame: on
    /// its first frame in the scene they keep `start` (the physics car's); then each wheel rolls by the distance moved
    /// along `forward` over its radius in `radii`. A jump of more than [`CUT_JUMP`] (a cut) rolls nothing.
    /// Wheels marked in `held` (a locked brake) do not turn.
    pub fn roll(
        &mut self,
        target: Target,
        at: Vec3,
        forward: Vec3,
        radii: [f32; 4],
        start: [f32; 4],
        held: [bool; 4],
    ) -> [f32; 4] {
        let Some(rolling) = self.rolling.iter_mut().find(|r| r.target == target) else {
            self.rolling.push(Rolling { target, at, forward, airborne: None, spin: start });
            return start;
        };
        rolling.forward = forward;
        let moved = at - std::mem::replace(&mut rolling.at, at);
        if moved.length() > CUT_JUMP {
            return rolling.spin;
        }
        let turned = rolled(rolling.spin, radii, moved.dot(forward));
        rolling.spin = std::array::from_fn(|i| if held[i] { rolling.spin[i] } else { turned[i] });
        rolling.spin
    }
}

impl CarMemory {
    /// Whether `target` still needs a repair, the scene having asked for `asked` so far; counts it as made.
    pub fn take_repair(&mut self, target: Target, asked: u32) -> bool {
        let entry = match self.repairs.iter_mut().find(|(t, _)| *t == target) {
            Some(entry) => entry,
            None => {
                self.repairs.push((target, 0));
                self.repairs.last_mut().expect("just pushed")
            }
        };
        let due = asked > entry.1;
        entry.1 = asked;
        due
    }

    /// Notes the scene's time this frame; gives the scene seconds since the last frame (0 on the first).
    pub fn tick(&mut self, time: f32) -> f32 {
        let dt = self.clock.map_or(0.0, |last| (time - last).max(0.0));
        self.clock = Some(time);
        dt
    }
}

/// Wheels at `spin` after rolling `travel` metres forward (negative backward), each by `travel / radius`.
pub fn rolled(spin: [f32; 4], radii: [f32; 4], travel: f32) -> [f32; 4] {
    std::array::from_fn(|i| spin[i] + travel / radii[i].max(0.05))
}

/// The ground under a car at height `z`: the first surface `probe(from, to)` finds going down from [`GROUND_ABOVE`]
/// above it to [`GROUND_BELOW`] below, else the ground it stood on `last`.
pub fn first_ground_below(probe: impl Fn(f32, f32) -> Option<f32>, z: f32, last: Option<f32>) -> Option<f32> {
    probe(z + GROUND_ABOVE, z - GROUND_BELOW).or(last)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A road at 0 m under a bridge at 10 m: the first of them going down from `from`, above `to`.
    fn stacked(from: f32, to: f32) -> Option<f32> {
        [10.0, 0.0].into_iter().find(|&h| h <= from && h >= to)
    }

    #[test]
    fn a_car_under_the_bridge_stands_on_the_road() {
        assert_eq!(first_ground_below(stacked, 0.4, None), Some(0.0));
    }

    #[test]
    fn a_car_on_the_bridge_stands_on_the_bridge() {
        assert_eq!(first_ground_below(stacked, 10.3, None), Some(10.0));
    }

    #[test]
    fn a_car_a_little_below_its_road_still_finds_it() {
        assert_eq!(first_ground_below(stacked, -2.5, None), Some(0.0));
    }

    #[test]
    fn no_ground_keeps_the_last_one() {
        let nothing = |_: f32, _: f32| None;
        assert_eq!(first_ground_below(nothing, 4.0, Some(1.5)), Some(1.5));
        assert_eq!(first_ground_below(nothing, 4.0, None), None);
    }

    #[test]
    fn a_metre_of_travel_turns_a_wheel_one_over_its_radius() {
        let spun = rolled([0.0, 1.0, 0.0, 0.0], [0.5, 0.5, 0.25, 0.25], 1.0);
        assert_eq!(spun, [2.0, 3.0, 4.0, 4.0]);
        assert_eq!(rolled([0.0; 4], [0.5; 4], -1.0), [-2.0; 4], "backward turns them back");
    }

    #[test]
    fn the_wheels_roll_with_the_car_and_not_over_a_cut() {
        let mut memory = CarMemory::default();
        let radii = [0.5; 4];
        let start = memory.roll(Target::Player, Vec3::ZERO, Vec3::X, radii, [0.3; 4], [false; 4]);
        assert_eq!(start, [0.3; 4], "the first frame keeps the car's own wheels");
        let after = memory.roll(Target::Player, Vec3::new(1.0, 0.5, 0.0), Vec3::X, radii, [0.0; 4], [false; 4]);
        assert!((after[0] - 2.3).abs() < 1e-5, "a metre forward: {after:?}");
        let cut = memory.roll(Target::Player, Vec3::new(100.0, 0.0, 0.0), Vec3::X, radii, [0.0; 4], [false; 4]);
        assert_eq!(cut, after, "a cut does not spin the wheels");
        let still = memory.roll(Target::Player, Vec3::new(100.0, 0.0, 0.0), Vec3::X, radii, [0.0; 4], [false; 4]);
        assert_eq!(still, after, "standing still");
        let other = memory.roll(Target::Traffic(2), Vec3::ZERO, Vec3::X, radii, [0.0; 4], [false; 4]);
        assert_eq!(other, [0.0; 4], "each car has its own wheels");
    }

    #[test]
    fn locked_wheels_do_not_turn_and_repairs_are_made_once() {
        let mut memory = CarMemory::default();
        let held = [false, false, true, true];
        memory.roll(Target::Player, Vec3::ZERO, Vec3::X, [0.5; 4], [0.0; 4], held);
        let after = memory.roll(Target::Player, Vec3::X, Vec3::X, [0.5; 4], [0.0; 4], held);
        assert_eq!(after, [2.0, 2.0, 0.0, 0.0]);
        assert!(!memory.take_repair(Target::Player, 0));
        assert!(memory.take_repair(Target::Player, 1));
        assert!(!memory.take_repair(Target::Player, 1), "once per request");
        assert!(memory.take_repair(Target::Player, 2));
    }

    #[test]
    fn the_opening_crest_carries_vertical_speed_until_landing_and_resets_at_cuts() {
        let target = Target::Player;
        let mut memory = CarMemory::default();
        for hz in [30, 60, 120] {
            let dt = 1.0 / hz as f32;
            let uphill = Vec3::new(1.0, 0.0, 0.14).normalize();
            memory.roll(target, Vec3::ZERO, uphill, [0.3; 4], [0.0; 4], [false; 4]);
            let mut peak = 0.0_f32;
            for step in 1..=hz {
                let mut at = Vec3::X * (50.0 * dt * step as f32);
                memory.opening_crest(target, &mut at, true, dt);
                memory.roll(target, at, Vec3::X, [0.3; 4], [0.0; 4], [false; 4]);
                peak = peak.max(at.z);
            }
            assert!((peak - 1.04).abs() < 0.01);
            assert_eq!(memory.rolling[0].at.z, 0.0);
            memory.roll(target, Vec3::ZERO, uphill, [0.3; 4], [0.0; 4], [false; 4]);
            let mut cut = Vec3::X * 100.0;
            assert!(!memory.opening_crest(target, &mut cut, true, dt));
            assert_eq!(cut.z, 0.0);
        }
    }

    #[test]
    fn the_memory_keeps_one_ground_per_car() {
        let mut memory = CarMemory::default();
        memory.set_ground(Target::Player, Vec3::Z * 1.0);
        memory.set_ground(Target::Traffic(3), Vec3::Z * 2.0);
        memory.set_ground(Target::Player, Vec3::Z * 4.0);
        assert_eq!(memory.ground(Target::Player, Vec3::ZERO), Some(4.0));
        assert_eq!(memory.ground(Target::Player, Vec3::X * 20.0), None);
        assert_eq!(memory.ground(Target::Traffic(3), Vec3::ZERO), Some(2.0));
        assert_eq!(memory.ground(Target::Spawned(3), Vec3::ZERO), None);
    }
}
