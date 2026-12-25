//! The profile's persistent difficulty adjustment. See docs/specs/career-racer-matching.md.

use blackbox_driver::ramp;
use blackbox_race::{Race, RaceEvent};
use nfsmw_data::gameplay::RaceType;

use super::RaceSession;
use crate::scenes::world::WorldScene;

/// The driver reads the character's skill and the profile bonus before the first catch-up sample.
pub(super) fn base_skill(skill: f32, bonus: f32) -> f32 {
    let weight = match bonus.is_sign_positive() {
        true => 0.5 + 0.5 * skill,
        false => 0.5 - 0.25 * skill,
    };
    (skill + bonus * weight).clamp(0.0, 1.0)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Decision {
    Finish(usize),
    PlayerOut,
    Restart,
    Results,
}

impl Decision {
    pub(super) fn from_event(event: &RaceEvent) -> Option<Self> {
        match *event {
            RaceEvent::Finished { racer, .. } => Some(Self::Finish(racer)),
            RaceEvent::KnockedOut { racer: 0 } => Some(Self::PlayerOut),
            RaceEvent::Over => Some(Self::Results),
            _ => None,
        }
    }
}

impl WorldScene {
    /// A loss can be decided while the player is still driving. Do not apply it
    /// again at the player's finish, at the results, or on a subsequent restart.
    pub(super) fn update_career_difficulty(&self, session: &mut RaceSession, decision: Decision) {
        if !session.options.career || session.adaptive_decided || session.origin.race.story.no_post_race_screen {
            return;
        }
        let Some(engine) = &session.engine else { return };
        let length = session
            .route
            .as_deref()
            .filter(|route| !route.steps.is_empty())
            .map_or(session.origin.race.params.route_length, |route| route.length);
        let Some(delta) = adjustment(engine, session.kind, length, decision) else { return };
        session.adaptive_decided = true;
        if delta == 0.0 {
            return;
        }
        self.career.handle.with(|career| {
            let previous = career.settings.adaptive_difficulty();
            career.settings.set_adaptive_difficulty(previous + delta);
            log::debug!(
                "career: {} {decision:?}, adaptive difficulty {previous:.4} -> {:.4}",
                session.event,
                career.settings.adaptive_difficulty()
            );
        });
    }
}

/// A missing decision is distinct from a close win that settles the bonus without changing it.
fn adjustment(race: &Race, kind: RaceType, length: f32, decision: Decision) -> Option<f32> {
    let racers = race.racers();
    let player = racers.first()?;
    if !player.human || racers.len() < 2 || racers[1..].iter().any(|r| r.human) || length <= 0.0 || !length.is_finite()
    {
        return None;
    }
    let rivals = &racers[1..];
    let progress = (player.percent * 0.01).clamp(0.0, 1.0);
    let best = rivals.iter().filter(|r| r.racing()).map(|r| r.percent).fold(0.0, f32::max);
    if decision == Decision::Restart || (decision == Decision::PlayerOut && kind != RaceType::Knockout) {
        let gap = length * (best * 0.01 - progress);
        return Some(-0.4 * progress * ramp(gap, 0.0, 300.0));
    }
    if kind == RaceType::SpeedTrap {
        if decision != Decision::Results {
            return None;
        }
        let other = rivals.iter().map(|r| r.traps.points()).fold(0.0, f32::max);
        return score_adjustment(player.traps.points(), other);
    }
    match decision {
        Decision::Finish(0) => Some(win_margin(best, length)),
        Decision::Finish(_) => Some(loss_margin(progress, length * (1.0 - progress))),
        Decision::PlayerOut => {
            let lap = length / race.course().laps.max(1) as f32;
            Some(loss_margin(progress, (length * (1.0 - progress)) % lap))
        }
        _ => None,
    }
}

fn win_margin(nearest_percent: f32, length: f32) -> f32 {
    if nearest_percent <= 0.0 {
        return 0.0;
    }
    let remaining = length * (100.0 - nearest_percent) * 0.01;
    0.4 * ramp(remaining, 200.0, 750.0)
}

fn loss_margin(progress: f32, remaining: f32) -> f32 {
    if remaining <= 0.0 {
        return 0.0;
    }
    -(0.1 + 0.3 * ramp(remaining, 0.0, 300.0)) * progress
}

fn score_adjustment(player: f32, best: f32) -> Option<f32> {
    if player <= 0.0 || best <= 0.0 {
        return None;
    }
    let margin = (player - best) / player.max(best);
    if margin > 0.0 {
        return Some(0.2 * ramp(margin, 0.05, 0.2));
    }
    Some(-0.2 * ramp(-margin, 0.0, 0.2))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn signed_bonus_applies_before_per_racer_catch_up() {
        assert!((base_skill(0.0, 26869.0 / 32767.0) - 0.41000092).abs() < 1e-6);
        assert_eq!(base_skill(0.0, 1.0), 0.5);
        assert_eq!(base_skill(0.5, -1.0), 0.125);
        assert_eq!(base_skill(0.5, 0.0), 0.5);
        assert_eq!(base_skill(0.8, 0.5), 1.0);
        assert_eq!(base_skill(0.0, -0.5), 0.0);
    }

    #[test]
    fn a_close_win_leaves_the_stored_bonus_unchanged() {
        assert_eq!(win_margin(98.833, 5556.17), 0.0);
        assert_eq!(win_margin(0.0, 5556.17), 0.0);
        assert!((win_margin(52.5, 1000.0) - 0.2).abs() < 1e-6);
        assert_eq!(win_margin(60.0, 4000.0), 0.4);
        assert!((loss_margin(0.5, 500.0) + 0.2).abs() < 1e-6);
        assert!((loss_margin(0.9, 150.0) + 0.225).abs() < 1e-6);
    }

    #[test]
    fn a_measured_circuit_loss_is_applied_at_the_rivals_finish() {
        let start = 26869.0 / 32767.0;
        let progress = 98.197_815 * 0.01;
        let remaining = (100.0 - 98.197_815) * 6821.782 * 0.01;
        let result = start + loss_margin(progress, remaining);
        assert_eq!((result * 32767.0) as i16, 19695);
    }

    #[test]
    fn speed_trap_compares_points_and_requires_a_score_from_both_sides() {
        assert_eq!(score_adjustment(0.0, 200.0), None);
        assert_eq!(score_adjustment(100.0, 0.0), None);
        assert_eq!(score_adjustment(100.0, 96.0), Some(0.0));
        assert_eq!(score_adjustment(100.0, 80.0), Some(0.2));
        assert_eq!(score_adjustment(80.0, 100.0), Some(-0.2));
    }
}
