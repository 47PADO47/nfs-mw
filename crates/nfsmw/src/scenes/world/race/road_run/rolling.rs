//! The guide uses the physical course throughout. Only the distances
//! reported to the mod are relative to the two positions at GO.
use super::*;
use crate::hud::Count;

#[derive(Default)]
pub(super) struct Roll {
    pub enabled: bool,
    waiting: f32,
    aligned: bool,
    left: Option<f32>,
    origin: [f32; 2],
    go: f32,
}

impl Roll {
    pub(super) fn ready(&self) -> bool {
        !self.enabled || self.left == Some(0.)
    }

    fn count(&self) -> Option<Count> {
        match self.left? {
            t if t > 2. => Some(Count::Three),
            t if t > 1. => Some(Count::Two),
            t if t > 0. => Some(Count::One),
            _ if self.go > 0. => Some(Count::Go),
            _ => None,
        }
    }

    // Give the driver time to draw level before counting. At a standstill
    // either bumper may be slightly behind. No warp or forced player input.
    fn stage(&mut self, s: &RoadState, rival_speed: f32, forward: bool, dt: f32) -> Option<bool> {
        let close = s.gap <= 24. && (s.speed - rival_speed).abs() <= 8.;
        let on_course = forward && s.deviation[0] < 30. && s.deviation[1] < 38. && s.wrong_level == 0;
        if self.left.is_none() {
            self.waiting += dt;
            if !close || !on_course {
                return (self.waiting < 9. && s.gap < 115.).then_some(false);
            }
            self.left = Some(3.);
            return Some(true);
        }
        let left = self.left.as_mut()?;
        *left = (*left - dt).max(0.);
        if *left > 0. {
            return Some(false);
        }
        if !close || !on_course || s.crossed != 0 || (s.progress[0] - s.progress[1]).abs() > 25. {
            return None;
        }
        self.origin = s.progress;
        self.go = 1.5;
        Some(false)
    }

    fn score(&self, s: &mut RoadState) {
        let length = (s.length - self.origin[0]).max(1.);
        for (station, start) in s.progress.iter_mut().zip(self.origin) {
            *station = (*station - start) * length / (s.length - start).max(1.);
        }
        s.length = length;
    }
}

impl WorldScene {
    pub(in crate::scenes::world) fn road_count(&self) -> Option<Count> {
        self.race_mods.run.as_ref()?.roll.count()
    }
}

impl Run {
    pub(super) fn roll_update(&mut self, scene: &mut WorldScene, s: &mut RoadState) -> Option<()> {
        let leg = self.leg.as_mut()?;
        let dt = std::mem::take(&mut leg.rolling_dt);
        if !self.roll.ready() {
            let t = scene.traffic.as_ref()?;
            let (_, _, speed) = t.racers().find(|r| r.0 == SLOT)?;
            let car = pose(scene)?;
            let (_, direction) = leg.route.point_at(t.road_graph().0, s.progress[0])?;
            let [x, y] = t.racer_heading(SLOT)?;
            let forward = car.forward.dot(direction) > 0.35 && Vec3::new(-y, 0., x).dot(direction) > 0.35;
            if self.roll.stage(s, speed, forward, dt)? {
                scene.nis.begin_countdown_audio("GenericStart");
            }
            if !self.roll.ready() {
                let t = scene.traffic.as_mut()?;
                let lane = (!self.roll.aligned).then_some((car.position, direction));
                t.pace_road_driver(SLOT, leg.index[1], pace(s.speed, s.ahead, speed, dt), lane)?;
                self.roll.aligned = true;
                s.countdown = self.roll.left.unwrap_or(4.);
                s.progress = [0.; 2];
                s.crossed = 0;
                return Some(());
            }
            leg.time = 0.;
            s.dt = 0.;
            scene.traffic.as_mut()?.pace_road_driver(SLOT, leg.index[1], speed, None)?;
            leg.trace = trace::Trace::open(scene, &self.spawn, self.start.as_ref()?, leg.route.length);
        }
        if self.roll.go > 0. {
            self.roll.go -= dt;
            if self.roll.go <= 0. {
                scene.nis.end_countdown_audio();
            }
        }
        leg.steer(scene)?;
        leg.recover(scene, s);
        if self.roll.enabled {
            self.roll.score(s);
        }
        Some(())
    }
}

fn pace(speed: f32, ahead: f32, rival: f32, dt: f32) -> f32 {
    // Keep rolling while the player catches up. Slowing to walking speed
    // for a large gap forces a hard launch just as the cars draw level.
    let desired = (speed - 0.6 * ahead).clamp(speed - (speed * 0.25).min(12.), speed + 18.);
    desired.clamp((rival - 6. - dt * 6.).max(0.), rival + 14.).min(100.)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn road_run_countdown_zeroes_both_cars_at_three_speeds() {
        for speed in [0., 60. / 3.6, 220. / 3.6] {
            let mut r = Roll { enabled: true, ..Default::default() };
            let mut s = RoadState { speed, length: 8000., gap: 11., ..Default::default() };
            assert!(r.stage(&s, speed, true, 0.).unwrap());
            for count in [Count::Three, Count::Two, Count::One] {
                assert!(!r.ready());
                assert_eq!(r.count(), Some(count));
                s.progress[0] += speed;
                s.progress[1] = s.progress[0] + 11.;
                r.stage(&s, speed, true, 1.).unwrap();
            }
            assert!(r.ready());
            assert_eq!(r.count(), Some(Count::Go));
            r.score(&mut s);
            assert_eq!(s.progress, [0.; 2]);
            assert!((s.length - (8000. - 3. * speed)).abs() < 0.01);
            assert!(pace(speed, -10., speed, 0.1) > speed);
            assert!(pace(speed, 10., speed, 0.1) <= speed);
        }
    }

    #[test]
    fn road_run_waves_off_separated_or_reversed_starts() {
        let mut r = Roll { enabled: true, ..Default::default() };
        let mut s = RoadState { speed: 40., gap: 40., ..Default::default() };
        assert!(!r.stage(&s, 20., true, 1.).unwrap());
        s.gap = 8.;
        assert!(r.stage(&s, 40., true, 1.).unwrap());
        assert!(r.stage(&s, 10., true, 3.).is_none());
        let mut r = Roll { enabled: true, ..Default::default() };
        assert!(!r.stage(&s, 40., false, 8.).unwrap());
        assert!(r.stage(&s, 40., false, 1.).is_none());
    }
}
