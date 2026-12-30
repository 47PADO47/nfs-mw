//! The scene owns the vehicle. Only its requesting mod may control it.
//! One outstanding order, consumed on the next scene update.
use blackbox_modding::abi::{BB_ERR_ARG, BB_ERR_NOT_READY};
use nfsmw_modding::abi::road::{RoadOrder, RoadState, order, phase};
use nfsmw_modding::host::BackendResult;
use std::cell::RefCell;

#[derive(Default)]
struct Feed {
    subscribed: bool,
    owner: Option<String>,
    pending: Option<RoadOrder>,
    state: RoadState,
}

thread_local! {static FEED:RefCell<Feed>=RefCell::default();}

pub fn state(owner: &str) -> RoadState {
    FEED.with_borrow_mut(|f| {
        f.subscribed = true;
        if f.owner.as_deref().is_some_and(|id| id != owner) {
            return RoadState { phase: phase::BUSY, ..Default::default() };
        }
        f.state
    })
}

pub fn queue(owner: &str, cmd: RoadOrder) -> BackendResult<()> {
    if !valid(&cmd) {
        return Err(BB_ERR_ARG);
    }
    FEED.with_borrow_mut(|f| {
        if f.pending.is_some() || f.owner.as_deref().is_some_and(|id| id != owner) {
            return Err(BB_ERR_NOT_READY);
        }
        let allowed = match cmd.action {
            order::SPAWN => f.state.phase == phase::READY,
            order::CRUISE | order::START => f.state.phase == phase::CRUISING,
            order::DISPLAY | order::FINISH => f.state.phase == phase::RUNNING,
            order::CLEAR => f.owner.is_some(),
            _ => false,
        };
        if !allowed {
            return Err(BB_ERR_NOT_READY);
        }
        f.owner.get_or_insert_with(|| owner.to_owned());
        f.pending = Some(cmd);
        Ok(())
    })
}

fn valid(c: &RoadOrder) -> bool {
    if !(0.0..=1.0).contains(&c.catch_up)
        || !(0.0..=1.0).contains(&c.base_boost)
        || !(0.0..=1.0).contains(&c.ease_off)
        || !(0.0..=100.0).contains(&c.speed)
        || c.lights > 2
        || c.title.text().is_none()
        || c.line.text().is_none()
    {
        return false;
    }
    match c.action {
        order::SPAWN => {
            (0.0..=1.0).contains(&c.skill)
                && (0.0..=2000.0).contains(&c.marker_radius)
                && c.style <= 8
                && (0.0..=1.0).contains(&c.performance)
                && (8.0..=300.0).contains(&c.offset.abs())
                && c.car
                    .text()
                    .is_some_and(|s| !s.is_empty() && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
        }
        order::START => {
            (500.0..=16000.0).contains(&c.meters)
                && (c.countdown == 0. || c.countdown == 3.)
                && (0.0..=4.0).contains(&c.heat)
                && (c.stake == 0 || (c.countdown == 3. && c.cash > 0))
                && c.blocked.iter().all(|&[_, mask]| mask <= 3)
                && (c.recovery_delay == 0. || (6.0..=60.).contains(&c.recovery_delay))
                && (0.0..=10.).contains(&c.turn_penalty)
                && c.avoid
                    .iter()
                    .chain([&c.extra_avoid])
                    .all(|[x, y, r]| x.is_finite() && y.is_finite() && (0.0..=2000.).contains(r))
        }
        order::FINISH => (0.0..=4.0).contains(&c.heat) && (c.stake == 0 || c.cash == 0),
        order::DISPLAY | order::CRUISE | order::CLEAR => true,
        _ => false,
    }
}

pub fn subscribed() -> bool {
    FEED.with_borrow(|f| f.subscribed)
}
pub fn take() -> Option<RoadOrder> {
    FEED.with_borrow_mut(|f| f.pending.take())
}

/// A quit can land between the mod submitting FINISH and the next scene update.
pub(crate) fn pending_finish() -> Option<RoadOrder> {
    FEED.with_borrow(|f| f.pending.filter(|c| c.action == order::FINISH))
}
pub fn publish(state: RoadState) {
    FEED.with_borrow_mut(|f| {
        f.state = state;
        if matches!(state.phase, phase::BLOCKED | phase::READY) {
            f.owner = None;
        }
    });
}

pub fn reset() {
    FEED.with_borrow_mut(|f| *f = Feed::default());
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn road_run_rejects_replay_and_other_owners() {
        reset();
        publish(RoadState { phase: phase::READY, ..Default::default() });
        let mut spawn = RoadOrder::new(order::SPAWN);
        spawn.offset = -10.;
        spawn.car = nfsmw_modding::abi::BbName::new("car").unwrap();
        queue("a", spawn).unwrap();
        assert_eq!(state("b").phase, phase::BUSY);
        assert!(queue("b", RoadOrder::new(order::CLEAR)).is_err());
        assert_eq!(take(), Some(spawn));
        publish(RoadState { phase: phase::RUNNING, ..Default::default() });
        let finish = RoadOrder::new(order::FINISH);
        assert!(queue("b", finish).is_err());
        queue("a", finish).unwrap();
        assert!(queue("a", finish).is_err());
        assert_eq!(take(), Some(finish));
        publish(RoadState { phase: phase::SAVED, ..Default::default() });
        assert!(queue("a", finish).is_err());
        reset();
    }

    #[test]
    fn road_run_rejects_nonfinite_inputs() {
        let mut spawn = RoadOrder::new(order::SPAWN);
        spawn.offset = 15.;
        spawn.car = nfsmw_modding::abi::BbName::new("car").unwrap();
        for radius in [f32::NAN, f32::INFINITY, -1., 2001.] {
            spawn.marker_radius = radius;
            assert!(!valid(&spawn));
        }
        let mut run = RoadOrder::new(order::DISPLAY);
        run.catch_up = 1.01;
        assert!(!valid(&run));
        run.catch_up = 1.;
        run.ease_off = f32::NAN;
        assert!(!valid(&run));
        let mut run = RoadOrder::new(order::START);
        run.meters = 8000.;
        run.blocked[0] = [12, 4];
        assert!(!valid(&run));
        run.blocked[0] = [12, 3];
        for boost in [-0.1, 1.1, f32::NAN] {
            run.base_boost = boost;
            assert!(!valid(&run));
        }
        run.base_boost = 1.;
        run.avoid[0] = [1., 2., f32::NAN];
        assert!(!valid(&run));
        run.avoid[0][2] = 100.;
        assert!(valid(&run));
        for meters in [f32::NAN, f32::INFINITY, 0., 1e8] {
            run.meters = meters;
            assert!(!valid(&run));
        }
    }
}
