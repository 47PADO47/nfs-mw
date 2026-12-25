//! Pursuit state follows race lifetime rather than the availability of `WorldScene::race` during a frame.

use nfsmw_data::gameplay::{Race, RaceType};

use crate::scenes::world::ai::PursuitContext;

pub(super) fn context_of(race: &Race, options: &super::RaceOptions) -> PursuitContext {
    PursuitContext {
        racing: true,
        race_heat_active: false,
        pursuit_event: race.params.pursuit_race,
        career_event: options.career,
        challenge: race.race_type == Some(RaceType::Challenge),
        final_pursuit: race.name == "race_bin_01/epic_pursuit",
        heat_session: super::heat::chase_heat(options.heat).is_some(),
        startup_race: options.from_menu,
        bust_restarts: false,
        event_heat: race.params.pursuit_heat,
    }
}

impl crate::scenes::world::WorldScene {
    pub(super) fn sync_race_pursuit_context(&mut self, session: &super::RaceSession) {
        let mut context = context_of(&session.origin.race, &session.options);
        context.race_heat_active = session.stage == super::Stage::Running
            && session.engine.as_ref().is_none_or(|engine| engine.phase() == blackbox_race::Phase::Racing);
        // A pursuit challenge judges the bust itself, a Heat Level race ends as a loss and co-op pays its ticket at once.
        context.bust_restarts = session.challenge.is_none() && session.heat_chase.is_none() && self.coop.is_none();
        if let Err(why) = crate::scenes::world::ai::configure_pursuit_context(self, context) {
            log::warn!("race: could not select pursuit context: {why}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forced_special_heat_does_not_identify_the_final_event() {
        let mut context =
            PursuitContext { racing: true, race_heat_active: true, challenge: true, ..Default::default() };
        context.event_heat.force_heat = 6.0;
        assert!(!context.final_pursuit);
        assert_eq!(context.table(), nfsmw_data::pursuit::PursuitTable::Race);
    }
}
