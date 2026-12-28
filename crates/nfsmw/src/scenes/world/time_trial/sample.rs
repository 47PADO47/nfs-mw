//! Race-clock samples. Record every physics tick so even the fastest wheel rotation
//! follows the same short arc as the player. A reset is a cut, never a long slide.
use super::super::drive::{CarPose, DrawOptions, Drive};
use glam::{Quat, Vec3};
use nfsmw_data::car::WheelPose;

#[derive(Clone, Copy, Debug)]
pub(super) struct Sample {
    pub time: f32,
    pub pose: CarPose,
    tilt: Quat,
    steering: f32,
    flags: u8,
}

const HEAD: u8 = 1;
const BRAKE: u8 = 2;
const REVERSE: u8 = 4;
const NITRO: u8 = 8;
const CUT: u8 = 16;
pub(super) const BYTES: usize = 58;
pub(super) const LIMIT: usize = 60 * 60 * 60 * 2; // Two hours at 60 Hz.

impl Sample {
    pub fn capture(time: f32, drive: &Drive, before: Option<&Self>) -> Self {
        let sim = drive.sim();
        let pose = drive.physics_pose();
        let mut flags = 0;
        if drive.headlights {
            flags |= HEAD;
        }
        if drive.visible_brake() > 0.0 {
            flags |= BRAKE;
        }
        if sim.is_some_and(|s| s.telemetry().gear < 0) {
            flags |= REVERSE;
        }
        if drive.nitrous_burning() {
            flags |= NITRO;
        }
        if before.is_some_and(|b| {
            let distance = b.pose.position.distance(pose.position);
            distance > 0.5 + 160.0 * (time - b.time) || b.pose.rotation.dot(pose.rotation).abs() < 0.9
        }) {
            flags |= CUT;
        }
        Self { time, pose, tilt: drive.body_tilt(), steering: sim.map_or(0.0, |s| s.steering_input()), flags }
    }

    pub fn draw(self) -> DrawOptions<'static> {
        DrawOptions {
            lamps: [self.flags & HEAD != 0, self.flags & BRAKE != 0],
            reverse: self.flags & REVERSE != 0,
            nos_lamps: self.flags & NITRO != 0,
            steering: self.steering,
            body_tilt: self.tilt,
            ..Default::default()
        }
    }

    pub fn at(samples: &[Self], time: f32) -> Option<Self> {
        let i = samples.partition_point(|s| s.time <= time);
        let a = *samples.get(i.checked_sub(1)?)?;
        let Some(b) = samples.get(i) else { return (time <= a.time).then_some(a) };
        if b.flags & CUT != 0 {
            return Some(a);
        }
        let t = (time - a.time) / (b.time - a.time);
        Some(Self {
            time,
            pose: a.pose.lerp(&b.pose, t),
            tilt: a.tilt.slerp(b.tilt, t),
            steering: a.steering + (b.steering - a.steering) * t,
            flags: a.flags,
        })
    }

    pub fn encode(self, bytes: &mut Vec<u8>) {
        for v in [self.time, self.pose.position.x, self.pose.position.y, self.pose.position.z] {
            bytes.extend(v.to_le_bytes());
        }
        let mut short = |v: f32| bytes.extend((v.round() as i16).to_le_bytes());
        for v in self.pose.rotation.to_array().into_iter().chain(self.tilt.to_array()) {
            short(v * 32767.0);
        }
        for w in self.pose.wheels {
            short(w.steer * 10000.0);
            short(w.spin * 5000.0);
            short(w.travel * 10000.0);
        }
        bytes.push((self.steering * 127.0).round() as i8 as u8);
        bytes.push(self.flags);
    }

    pub fn decode(chunk: &[u8]) -> Option<Self> {
        let mut data = chunk.as_chunks::<4>().0.iter();
        let mut scalar = || Some(f32::from_le_bytes(*data.next()?));
        let time = scalar()?;
        let position = Vec3::new(scalar()?, scalar()?, scalar()?);
        if !(0.0..=7200.0).contains(&time) || !position.is_finite() || position.abs().max_element() > 1e6 {
            return None;
        }
        let mut data = chunk.get(16..56)?.as_chunks::<2>().0.iter();
        let mut short = || Some(f32::from(i16::from_le_bytes(*data.next()?)));
        let mut rotation = || {
            let q = Quat::from_xyzw(short()?, short()?, short()?, short()?) / 32767.0;
            (0.99..1.01).contains(&q.length_squared()).then(|| q.normalize())
        };
        let (rotation, tilt) = (rotation()?, rotation()?);
        let mut wheels = [WheelPose { steer: 0., spin: 0., travel: 0. }; 4];
        for wheel in &mut wheels {
            *wheel = WheelPose { steer: short()? / 10000.0, spin: short()? / 5000.0, travel: short()? / 10000.0 };
        }
        Some(Self {
            time,
            pose: CarPose { position, rotation, wheels },
            tilt,
            steering: f32::from(*chunk.get(56)? as i8) / 127.,
            flags: *chunk.get(57)?,
        })
    }
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    pub(in crate::scenes::world::time_trial) fn frame(time: f32) -> Sample {
        Sample {
            time,
            pose: CarPose {
                position: Vec3::X * time,
                rotation: Quat::from_rotation_z(time),
                wheels: [WheelPose { steer: time, spin: time, travel: 0.05 }; 4],
            },
            tilt: Quat::IDENTITY,
            steering: time,
            flags: HEAD | NITRO,
        }
    }

    #[test]
    fn replay_interpolates_between_ticks_and_cuts_on_reset() {
        let mut frames = [frame(0.), frame(1.)];
        let mid = Sample::at(&frames, 0.5).unwrap();
        assert_eq!(mid.pose.position, Vec3::X * 0.5);
        assert!(mid.pose.rotation.abs_diff_eq(Quat::from_rotation_z(0.5), 0.0001));
        assert_eq!(mid.pose.wheels[0].steer, 0.5);
        assert!(Sample::at(&frames, 1.1).is_none());
        frames[1].flags |= CUT;
        assert_eq!(Sample::at(&frames, 0.99).unwrap().pose, frames[0].pose);
        assert_eq!(Sample::at(&frames, 1.).unwrap().pose, frames[1].pose);
        assert_eq!(Sample::at(&frames, 0.).unwrap().pose, frames[0].pose);
    }

    #[test]
    fn packed_sample_round_trips_pose_lamps_and_wheels() {
        let mut bytes = Vec::new();
        let s = frame(0.82);
        s.encode(&mut bytes);
        assert_eq!(bytes.len(), BYTES);
        let loaded = Sample::decode(&bytes).unwrap();
        assert_eq!(loaded.flags, s.flags);
        assert_eq!(loaded.pose.position, s.pose.position);
        assert!(loaded.pose.rotation.abs_diff_eq(s.pose.rotation, 0.0001));
        assert!((loaded.pose.wheels[1].spin - 0.82).abs() < 0.001);
        assert!(Sample::decode(&bytes[..54]).is_none());
        bytes[16..24].fill(0);
        assert!(Sample::decode(&bytes).is_none());
    }
}
