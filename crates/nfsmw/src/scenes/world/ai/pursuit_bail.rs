//! A chase called off by a race script (`docs/specs/story-flow.md` section 2.4).

use blackbox_pursuit::EndReason;

use super::TrafficWorld;
use crate::audio::{PursuitFeed, WorldEvent};

impl TrafficWorld {
    /// The chase as the radio reads it: the running one, or for one frame the one that was just called off.
    pub fn radio_feed(&self) -> Option<PursuitFeed> {
        self.pursuit_feed().or_else(|| self.speech_watch.bailed.as_deref().copied())
    }

    /// A race script calls the chase off (`EBailPursuit`): the radio says so, and the cops switch their lights off and
    /// drive away instead of leaving the road at once.
    pub fn bail_pursuit(&mut self) {
        if self.is_pursuing() {
            self.bail_player_pursuit();
        }
        self.bail_rival_pursuit();
    }

    fn bail_player_pursuit(&mut self) {
        self.note_speech(WorldEvent::ForcedBailout);
        self.speech_watch.bailed = self.pursuit_feed().map(Box::new);
        let cruise = self.search_cruise();
        for car in self.cars.iter_mut().filter(|car| car.is_cop()) {
            car.set_support(None);
            car.start_flee(cruise, &self.network, &self.index);
        }
        self.cops.requests.drop_chase_requests();
        self.pursuit = None;
        self.police.end(EndReason::None);
        self.seen_by_cops = false;
        self.roadblocks.end_chase();
    }
}
