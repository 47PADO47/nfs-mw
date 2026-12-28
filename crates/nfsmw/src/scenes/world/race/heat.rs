//! The police of a race, and what a custom race's Heat Level asks of them (`docs/specs/custom-race.md` section 4). A race with
//! police runs by one set of rules, whoever started it: the cops are locked out at the start, patrols come out later and a
//! chase begins when one of them notices a racer (`docs/specs/ai-pursuit-context.md`). Heat Level lets them into any track and
//! sets how heavy they are.

use nfsmw_data::gameplay::RaceParams;

use crate::scenes::world::ai::{RaceReset, TrafficWorld};

/// What a race does with the police when it starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Police {
    /// No police: any chase still on is called off and no cop comes out.
    CallOff,
    /// The police may join by the race rules. A pursuit race has the police its data gives it.
    Allow,
}

impl Police {
    /// Readies the world's police for the start, the first as much as a restart. A race with police starts clear of them:
    /// a chase that is on, its roadblocks and every cop go, and the cops stay out for the lockout, as the original resets
    /// them before every start (`docs/specs/ai-pursuit-context.md`, "Start"). The car keeps its heat, at least the race's
    /// forced level; a chosen Heat Level sets it. A pursuit race's police are its own.
    pub(super) fn ready(self, traffic: &mut TrafficWorld, params: &RaceParams, level: Option<u8>, from_menu: bool) {
        if self == Police::CallOff {
            return traffic.stop_pursuit();
        }
        let heat = traffic.heat_value();
        if !params.pursuit_race {
            traffic.reset_race_police(match from_menu {
                true => RaceReset::Menu,
                false => RaceReset::World,
            });
        }
        if let Some(heat) = start_heat(level, params, heat) {
            traffic.set_carried_heat(heat);
        }
    }
}

/// The heat the player's car starts with, when the race says one: the chosen level's, else the car's own `heat` raised to
/// the race's forced level.
fn start_heat(level: Option<u8>, params: &RaceParams, heat: f32) -> Option<f32> {
    let forced = params.force_heat_level.max(0) as f32;
    match level_heat(level) {
        Some(chosen) => Some(forced.max(chosen as f32)),
        None => (forced > 0.0).then(|| heat.max(forced)),
    }
}

/// The pursuit heat of a Heat Level: Minimum 1, Moderate 3, Maximum 5 (`0` is None, which has no police). **[ours]**
pub(super) fn level_heat(level: Option<u8>) -> Option<u32> {
    match level? {
        1 => Some(1),
        2 => Some(3),
        3 => Some(5),
        _ => None,
    }
}

/// A chosen level decides over a track's own flag. Pursuit events always keep their required police.
pub(super) fn police_of(level: Option<u8>, pursuit_race: bool, cops_in_race: bool) -> Police {
    let asked = match level {
        Some(_) => level_heat(level).is_some(),
        None => cops_in_race,
    };
    match pursuit_race || asked {
        true => Police::Allow,
        false => Police::CallOff,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chosen_level_lets_the_police_into_any_track_and_none_keeps_them_out() {
        for level in 1..=3 {
            assert_eq!(police_of(Some(level), false, false), Police::Allow);
        }
        assert_eq!(police_of(Some(0), false, false), Police::CallOff);
        assert_eq!(police_of(Some(0), false, true), Police::CallOff, "None decides over the track's flag");
        assert_eq!(police_of(Some(9), false, true), Police::CallOff, "a level the screens do not offer");
    }

    #[test]
    fn a_race_with_no_level_follows_its_data() {
        assert_eq!(police_of(None, false, true), Police::Allow, "career keeps the authored setting");
        assert_eq!(police_of(None, false, false), Police::CallOff);
        assert_eq!(police_of(None, true, false), Police::Allow);
        assert_eq!(police_of(Some(0), true, false), Police::Allow, "a pursuit race needs its police");
    }

    #[test]
    fn the_level_sets_the_heat_of_the_car_whatever_it_had() {
        let plain = RaceParams::default();
        let forced = RaceParams { force_heat_level: 4, ..RaceParams::default() };
        assert_eq!([1, 2, 3].map(|level| start_heat(Some(level), &plain, 4.5)), [Some(1.0), Some(3.0), Some(5.0)]);
        assert_eq!(start_heat(Some(1), &forced, 1.0), Some(4.0), "never below the race's forced level");
        assert_eq!(start_heat(None, &forced, 4.5), Some(4.5), "a career car keeps a higher heat");
        assert_eq!(start_heat(None, &plain, 2.5), None);
    }
}
