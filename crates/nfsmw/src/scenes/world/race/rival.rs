//! Feed only live offline opponents to the patrol search and publish their arrests through the race engine.
use crate::scenes::world::WorldScene;
use blackbox_race::{Phase, Race, RaceEvent};
use nfsmw_data::gameplay::RaceType;

impl WorldScene {
    pub(super) fn race_removals(&mut self, kind: RaceType, engine: &mut Race, events: &mut Vec<RaceEvent>) {
        self.drag_impacts(kind, engine, events);
        if self.rules.seed.is_some() || engine.racers().iter().skip(1).any(|r| r.human) {
            return;
        }
        let Some(world) = &mut self.traffic else { return };
        let running = engine.phase() == Phase::Racing;
        world.race_opponents(
            engine.racers().iter().enumerate().skip(1).filter_map(|(id, r)| (running && r.racing()).then_some(id)),
        );
        if running {
            for id in 1..engine.racers().len() {
                if world.opponent_busted(id) && engine.racers()[id].racing() {
                    events.extend(engine.knock_out(id));
                }
            }
        }
    }
}
