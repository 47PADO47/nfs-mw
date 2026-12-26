//! Race and event entries in career mode (`docs/specs/career-blacklist.md`, `docs/specs/world-markers.md`).
//!
//! Road prompts and map icons use the same unlocked, unfinished events. The Blacklist
//! pages handle replays separately (career-scripts-events section 5.1).

use nfsmw_career::blacklist::{BinRecord, BinState, Blacklist, EventResult, Reward, RewardEffect, apply_event_result};
use nfsmw_career::phone::{BinMoment, bin_messages};
use nfsmw_career::safehouse::FrontEndContext;
use nfsmw_career::safehouse::heat::scripted_heat;
use nfsmw_career::savefile::Trigger;
use nfsmw_career::settings::NodeStates;
use nfsmw_data::gameplay::RewardRecord;

use crate::career::{AutosaveInputs, Career, CareerRequest, grant_rewards, handle_autosave, race_event_id, reward_of};
use crate::scenes::world::WorldScene;
use crate::scenes::world::effects::entry_marks;
use crate::scenes::world::entry_zones::ZoneKind;

/// The Blacklist's bins, 1 to 15 (`FIRST_RIVAL_STAGE`).
pub(super) const LAST_BIN: u8 = 15;

/// Whether a race zone can be entered in the career.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::scenes::world) enum RaceEntry {
    /// Not career mode, or the race is not one the Blacklist knows (a prologue, tollbooth or challenge race).
    NotCareer,
    /// The Blacklist has not opened the race yet.
    Locked,
    /// The race is open. The event-start autosave has been raised.
    Open,
}

/// Whether the Blacklist lists a race as a free race of its bin or as a rival's boss race.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RaceKind {
    Free,
    Boss,
}

impl WorldScene {
    /// The career's answer to a race zone the car drove into, with its card up and Interact pressed. An open race
    /// raises the event-start autosave; the caller then shows the stub, or the locked card for a locked race.
    pub(in crate::scenes::world) fn career_enter_race(&mut self, name: &str) -> RaceEntry {
        let entry = self.roaming_entry(name);
        if entry == RaceEntry::Open
            && let Some(event) = self.gameplay.as_ref().and_then(|data| data.race_named(name)).map(race_event_id)
        {
            self.autosave_event_start(&event);
        }
        entry
    }

    /// Only a road interaction opens the preview. Commands and rival challenges have their own paths.
    pub(in crate::scenes::world) fn offer_road_event(&mut self, zone: &str) -> bool {
        if self.players.has_guests() || self.roaming_entry(zone) != RaceEntry::Open {
            return false;
        }
        let Some(event) = self.gameplay.as_ref().and_then(|data| data.race_named(zone)).map(race_event_id) else {
            return false;
        };
        let bin = self.career.handle.with(|career| {
            let (record, kind) = find_race(&career.blacklist, &event)?;
            (kind == RaceKind::Free).then_some(record.def.number)
        });
        let Some(bin) = bin.flatten() else { return false };
        self.career.requests.push_back(CareerRequest::EngageEvent { bin, event, zone: zone.to_owned() });
        true
    }

    /// Asks for the rival's page when the race `name` is an open one against a rival, and says whether it did: the race
    /// starts from the page (`docs/specs/career-rival-races.md`). With a second player the race starts at once.
    pub(in crate::scenes::world) fn career_show_rival(&mut self, name: &str) -> bool {
        if self.players.has_guests() || self.roaming_entry(name) != RaceEntry::Open {
            return false;
        }
        let Some(event) = self.gameplay.as_ref().and_then(|data| data.race_named(name)).map(race_event_id) else {
            return false;
        };
        let bin = self.career.handle.with(|career| rival_of(&career.blacklist, &event)).flatten();
        let Some(bin) = bin else { return false };
        self.career.requests.push_back(CareerRequest::RivalRaces { bin });
        true
    }

    /// A career race ended with the player in `place` (1 for first): the result goes to the Blacklist, which counts the
    /// race, opens the rival, enters the next bins and pays the race cash on a win, and the bin's race-win messages
    /// are queued (`docs/specs/career-blacklist.md` section 4.2, `docs/specs/career-phone.md` section 7).
    pub(in crate::scenes::world) fn career_race_finished(&mut self, event: &str, place: u8, cash_value: f32) {
        let series_complete = self.note_side_race(event, place);
        let rewards = self.race_rewards(event);
        let locked = self.career.handle.with(|career| locked_bin(&career.blacklist)).flatten();
        let phone = &mut self.career.phone;
        let finished = RaceFinish { event, place, cash_value, series_complete, rewards: rewards.as_ref() };
        let outcome = self.career.handle.with(|career| apply_race_finish(career, phone, &finished));
        let Some(outcome) = outcome else { return };
        // A win retires its trigger even when the rival stays locked.
        if place == 1 {
            self.career.locks.get_mut().invalidate();
            self.run_heat_step(locked);
        }
        let line = serde_json::json!({"event": event, "place": place, "cash_paid": outcome.cash_paid,
            "bins_done": format!("{:?}", outcome.bins_done), "bins_entered": format!("{:?}", outcome.bins_entered)});
        crate::parity::career_trace::record("career_race_result", line);
        log::info!(
            "career: race {event} placed {place}: cash {}, bins done {:?}, bins entered {:?}, {} car(s) releasable",
            outcome.cash_paid,
            outcome.bins_done,
            outcome.bins_entered,
            outcome.released_cars
        );
    }

    /// The heat step of the script of `bin`, the bin whose rival was still locked before this win.
    fn run_heat_step(&mut self, bin: Option<u8>) {
        let heat = self.career.handle.with(|career| {
            let record = career.blacklist.bin(bin?)?;
            scripted_heat(record.def.number, record.races_won.len())
        });
        let (Some(heat), Some(traffic)) = (heat.flatten(), self.traffic.as_mut()) else { return };
        traffic.set_live_heat(heat);
        log::info!("career: the script of the bin sets the heat to {heat}");
    }

    /// The reward list of the race `event` and whether it defers its rewards to the markers screen (`RaceStory`), or
    /// `None` when the install has no such race.
    fn race_rewards(&self, event: &str) -> Option<(Vec<RewardRecord>, bool)> {
        let data = self.gameplay.as_ref()?;
        let race = data.races.iter().find(|race| race_event_id(race) == event)?;
        Some((race.story.rewards.clone(), race.story.defer_rewards))
    }

    /// Notes a won race of a side bin (events `18.*`, `19.*`, `21.*`), which opens the races it lists, and says whether the
    /// challenge series is complete: every event of bin 19 but `19.8.31` (the tollbooth that belongs to bin 18) has been
    /// won **[unconfirmed]**: the spec leaves the optional races out, and this build knows none. The win goes to the
    /// event's race record, so a reloaded career keeps its ladders.
    fn note_side_race(&mut self, event: &str, place: u8) -> bool {
        if place != 1 || !super::ladder::is_side_event(event) {
            return false;
        }
        self.career.side_won.insert(event.to_owned());
        self.career.locks.get_mut().invalidate();
        self.career.handle.with(|career| {
            let mut nodes = career.settings.nodes();
            if let Err(e) = nodes.set_won_in_career(event) {
                log::warn!("race record of {event} not written: {e}");
            }
            career.settings.set_nodes(&nodes);
        });
        if !event.starts_with("19.") {
            return false;
        }
        let Some(data) = self.gameplay.as_ref() else { return false };
        data.races
            .iter()
            .map(crate::career::race_event_id)
            .filter(|id| id.starts_with("19.") && id != "19.8.31")
            .all(|id| self.career.side_won.contains(&id))
    }

    /// The race is over and the world is free roam again: the roaming-start autosave runs, as `SetRoaming` does. It
    /// waits while a beaten rival's arrival is due: that sequence holds the deferred rewards, which are not saved, and
    /// saves after its markers screen itself (`story-flow-2.md` section 4.6 step 3).
    pub(in crate::scenes::world) fn career_race_left(&mut self) {
        if self.career.handle.with(|career| arrival_pending(career)).unwrap_or(false) {
            log::info!("career: roaming autosave held until the rival arrival sequence");
            return;
        }
        let inputs = AutosaveInputs {
            context: FrontEndContext::CAREER,
            node_id: None,
            boss_race: false,
            gameplay_idle: true,
            profile_loaded: true,
        };
        handle_autosave(&self.career.handle, self.career.profiles.as_ref(), Trigger::RoamingStart, inputs);
    }

    /// The names of the race zones near the car whose events the career keeps shut: they get no disc on the road, as they
    /// get no icon on the map (`race_start_blips`).
    pub(in crate::scenes::world) fn shut_race_zones(&self) -> Vec<String> {
        let Some(car) = self.players.lead().map(|drive| drive.position()) else { return Vec::new() };
        self.refresh_race_locks();
        let near = self.entry.zones.near(car, entry_marks::DRAW_RANGE);
        near.filter(|zone| zone.kind == ZoneKind::Race && self.career_race_locked(&zone.name))
            .map(|zone| zone.name.clone())
            .collect()
    }

    /// The event-start autosave for an open race: the node is the race's event id. A boss race is flagged as one for
    /// the gate, which refuses it.
    fn autosave_event_start(&self, event: &str) {
        let boss = self.career.handle.with(|career| is_boss_race(&career.blacklist, event)).unwrap_or(false);
        let inputs = AutosaveInputs {
            context: FrontEndContext::CAREER,
            node_id: Some(event.to_owned()),
            boss_race: boss,
            // Entered from the roaming world, so the gameplay manager has no notification pending.
            gameplay_idle: true,
            profile_loaded: true,
        };
        let trigger = Trigger::EventStart { node: Some(event), race_flag: true };
        handle_autosave(&self.career.handle, self.career.profiles.as_ref(), trigger, inputs);
    }
}

/// The SMS that tells the player an impounded car can be released (`docs/specs/career-economy-flows.md` section 7).
const RELEASE_SMS: u32 = 120;

/// One finished career race as the world read it: the event id, the player's place, the race cash, whether it
/// completed the challenge series, and the race's reward list with its defer flag.
pub(super) struct RaceFinish<'a> {
    pub event: &'a str,
    pub place: u8,
    pub cash_value: f32,
    pub series_complete: bool,
    pub rewards: Option<&'a (Vec<RewardRecord>, bool)>,
}

/// Whether a beaten rival's arrival sequence (and any rewards it defers to the markers screen) is still to run.
pub(super) fn arrival_pending(career: &Career) -> bool {
    career.rival_beaten.is_some() || !career.popups.entries().is_empty()
}

/// Applies a finished race to the career: the Blacklist result, the bin's race-win messages, the release SMS and,
/// when a rival falls, the gauntlet's rewards and the pending arrival sequence.
pub(super) fn apply_race_finish(
    career: &mut Career,
    phone: &mut super::phone::PhoneState,
    finished: &RaceFinish<'_>,
) -> nfsmw_career::blacklist::EventOutcome {
    let result = EventResult {
        event: finished.event.to_owned(),
        placing: finished.place,
        cash_value: finished.cash_value,
        is_challenge: false,
        bin: 0,
        career: true,
        bounty_total: None,
        challenge_series_complete: finished.series_complete,
    };
    let outcome = apply_event_result(
        &mut career.settings,
        &mut career.blacklist,
        &mut career.milestones,
        &mut career.traps,
        &mut career.stable,
        &result,
    );
    career.award_bins(&outcome.bins_entered);
    let mut nodes = career.settings.nodes();
    if note_career_win(&mut nodes, finished.event, finished.place) {
        career.settings.set_nodes(&nodes);
    }
    let inbox = &mut career.settings.sms;
    if finished.place == 1
        && let Some((bin, won)) = races_won_in_bin(&career.blacklist, finished.event)
    {
        phone.queue_bin_messages(inbox, bin_messages(bin, BinMoment::RaceWins(won)));
    }
    if outcome.released_cars > 0 {
        phone.add_sms(inbox, RELEASE_SMS);
    }
    // A rival beaten by its last boss race: its gauntlet's rewards are granted now, and the safe house runs the arrival
    // sequence at the next entry (`flow_arrival.rs`). Bin 1 has no arrival: its last race is the final race, which has
    // its own end (`story-flow-2.md` section 5).
    let Some(bin) = outcome.bins_done.first().copied() else { return outcome };
    career.rival_beaten = outcome.bins_done.iter().copied().find(|bin| *bin > 1);
    if let Some((list, deferred)) = finished.rewards {
        grant_gauntlet(career, list, bin, *deferred);
    }
    outcome
}

/// Sets the won-in-career bit of `event`'s node when the player placed first (`docs/specs/story-flow.md` section 1.6
/// step 1: every first place in career, F-10). The prologue's events are in no bin, so the save's race records
/// (`career/state.rs`) never mark them; the resume rules read these bits (section 2.7). `true` when the list changed.
pub(super) fn note_career_win(nodes: &mut NodeStates, event: &str, place: u8) -> bool {
    if place != 1 || nodes.get(event).is_some_and(|state| state.won_in_career()) {
        return false;
    }
    match nodes.set_won_in_career(event) {
        Ok(()) => true,
        Err(e) => {
            log::warn!("race record of {event} not written: {e}");
            false
        }
    }
}

/// Grants the reward list of a gauntlet's last race once its rival is beaten (`story-flow-2.md` section 4.5, F-10). The
/// rewards go to the career at once, or to the popup queue when the race defers them. A pink slip names the rival's
/// preset car (`BL<bin>`); `grant_rewards` adds that car to the stable.
fn grant_gauntlet(career: &mut Career, rewards: &[RewardRecord], bin: u8, deferred: bool) {
    let list: Vec<Reward> = rewards.iter().map(|record| reward_of(record, bin)).collect();
    for effect in grant_rewards(career, &list, deferred) {
        match effect {
            RewardEffect::Unknown(reward) | RewardEffect::InventoryFull(reward) | RewardEffect::QueueFull(reward) => {
                log::warn!("reward {reward:?} is not granted")
            }
            other => log::info!("reward: {other:?}"),
        }
    }
}

/// The current bin, while its rival is locked: the state in which its script watches the races.
fn locked_bin(blacklist: &Blacklist) -> Option<u8> {
    let record = blacklist.bin(blacklist.current_bin())?;
    (record.state == Some(BinState::RivalLocked)).then_some(record.def.number)
}

/// The bin that lists `event` as a free race, and how many of its free races are won (the counter after this win).
fn races_won_in_bin(blacklist: &Blacklist, event: &str) -> Option<(u8, u8)> {
    let (record, kind) = find_race(blacklist, event)?;
    if kind != RaceKind::Free {
        return None;
    }
    let won = u8::try_from(record.races_won.len()).unwrap_or(u8::MAX);
    Some((record.def.number, won))
}

/// Judges a race zone's event id against the Blacklist. Pure: the caller reads the career.
pub(super) fn race_entry(blacklist: &Blacklist, event: &str) -> RaceEntry {
    let Some((record, kind)) = find_race(blacklist, event) else {
        return RaceEntry::NotCareer;
    };
    if race_open(record, kind, event) {
        return RaceEntry::Open;
    }
    RaceEntry::Locked
}

/// Whether the event is a rival's boss race in the Blacklist. False for a free race or an unknown event.
pub(super) fn is_boss_race(blacklist: &Blacklist, event: &str) -> bool {
    matches!(find_race(blacklist, event), Some((_, RaceKind::Boss)))
}

impl WorldScene {
    /// A replay can set a faster time, but the last rival's one-time awards stay earned.
    pub(in crate::scenes::world) fn replaying_final_leg(&self, event: &str) -> bool {
        self.career
            .handle
            .with(|career| {
                let complete = career.settings.flags.contains(nfsmw_career::settings::Flags::CAREER_COMPLETE);
                final_leg_won(&career.blacklist, event, complete)
            })
            .unwrap_or(false)
    }
}

fn final_leg_won(blacklist: &Blacklist, event: &str, complete: bool) -> bool {
    if event == nfsmw_career::blacklist::FINAL_RACE_EVENT {
        return complete;
    }
    let Some(record) = blacklist.bin(1) else { return false };
    record.def.rival_events.iter().any(|id| id == event)
        && (complete || record.rival_races_won.iter().any(|id| id == event))
}

/// The bin of the rival the race `event` is against.
fn rival_of(blacklist: &Blacklist, event: &str) -> Option<u8> {
    let (record, kind) = find_race(blacklist, event)?;
    (kind == RaceKind::Boss).then_some(record.def.number)
}

/// The bin that lists the event, and whether it lists it as a free race or a boss race. A boss race is checked first,
/// so an event listed both ways counts as a boss race.
fn find_race<'a>(blacklist: &'a Blacklist, event: &str) -> Option<(&'a BinRecord, RaceKind)> {
    for number in 1..=LAST_BIN {
        let Some(record) = blacklist.bin(number) else {
            continue;
        };
        if record.def.rival_events.iter().any(|id| id == event) {
            return Some((record, RaceKind::Boss));
        }
        if record.def.races.iter().any(|id| id == event) {
            return Some((record, RaceKind::Free));
        }
    }
    None
}

/// An entered bin keeps its unfinished free races. Only an unlocked rival has a road challenge.
fn race_open(record: &BinRecord, kind: RaceKind, event: &str) -> bool {
    let Some(state) = record.state else { return false };
    match kind {
        RaceKind::Free => !record.races_won.iter().any(|id| id == event),
        RaceKind::Boss => state == BinState::RivalUnlocked && !record.rival_races_won.iter().any(|id| id == event),
    }
}

#[cfg(test)]
#[path = "events_tests.rs"]
mod tests;
