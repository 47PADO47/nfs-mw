//! Pursuit state follows race lifetime rather than the availability of `WorldScene::race` during a frame.

use nfsmw_data::gameplay::{Race, RaceType};

use crate::scenes::world::ai::PursuitContext;

pub(super) fn context_of(race: &Race, options: &super::RaceOptions) -> PursuitContext {
    let mut event_heat = race.params.pursuit_heat;
    // Every racer of the race has at least the chosen heat, the opponents too.
    if let Some(chosen) = super::heat::level_heat(options.heat) {
        event_heat.force_heat = event_heat.force_heat.max(chosen as f32);
    }
    PursuitContext {
        racing: true,
        race_heat_active: false,
        pursuit_event: race.params.pursuit_race,
        dday: race.story.dday,
        career_event: options.career,
        challenge: race.race_type == Some(RaceType::Challenge),
        final_pursuit: super::final_race::is_final_race(race),
        startup_race: options.from_menu,
        bust_restarts: false,
        event_heat,
    }
}

/// Only ordinary statistic challenges judge the arrest as their result.
/// The finale is a story race and always uses the race restart menu in solo play.
fn restart_after_bust(context: PursuitContext, coop: bool) -> bool {
    !coop && (!context.challenge || context.final_pursuit)
}

impl crate::scenes::world::WorldScene {
    pub(super) fn sync_race_pursuit_context(&mut self, session: &super::RaceSession) {
        let mut context = context_of(&session.origin.race, &session.options);
        context.race_heat_active = session.stage == super::Stage::Running
            && session.engine.as_ref().is_none_or(|engine| engine.phase() == blackbox_race::Phase::Racing);
        context.bust_restarts = restart_after_bust(context, self.coop.is_some());
        if let Err(why) = crate::scenes::world::ai::configure_pursuit_context(self, context) {
            log::warn!("race: could not select pursuit context: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_final_challenge_restarts_after_the_arrest() {
        let mut context = PursuitContext { challenge: true, racing: true, ..Default::default() };
        assert!(!restart_after_bust(context, false));
        context.final_pursuit = true;
        assert!(restart_after_bust(context, false));
        assert!(!restart_after_bust(context, true));
    }

    #[test]
    fn forced_special_heat_does_not_identify_the_final_event() {
        let mut context =
            PursuitContext { racing: true, race_heat_active: true, challenge: true, ..Default::default() };
        context.event_heat.force_heat = 6.0;
        assert!(!context.final_pursuit);
        assert_eq!(context.table(), nfsmw_data::pursuit::PursuitTable::Race);
    }
}
