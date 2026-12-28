//! An installed Blacklist slice through the world's own race-result path: bin 15's races (a loss, then wins), its
//! rival gate, a lost then won rival challenge, the gauntlet rewards, and save/reload at each step.
use std::sync::Arc;

use game_install::GameDir;
use nfsmw_career::blacklist::{BinState, enter_first_bin};
use nfsmw_career::settings::NewCareer;
use nfsmw_data::gameplay::RewardRecord;

use super::events::{RaceEntry, RaceFinish, apply_race_finish, arrival_pending};
use super::locks::roaming_entry;
use super::phone::PhoneState;
use crate::career::{Career, CareerData, race_event_id};

#[test]
#[ignore = "needs installed gameplay records and engage triggers"]
fn installed_bl15_roaming_races_are_the_three_authored_world_events() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let data = CareerData::cached(&dir).unwrap();
    let gameplay = nfsmw_data::gameplay::cached(&dir).unwrap();
    let mut career = Career::new("map15", data, &NewCareer::default()).unwrap();
    enter_first_bin(&mut career.settings, &mut career.blacklist, &mut career.milestones, &mut career.traps);
    let side_won = Default::default();
    let admitted: std::collections::BTreeSet<_> = gameplay
        .races
        .iter()
        .filter(|race| roaming_entry(&gameplay, &career.blacklist, &side_won, race) != RaceEntry::Locked)
        .map(race_event_id)
        .collect();
    assert_eq!(admitted, ["15.1.1", "15.2.1", "15.3.1"].map(str::to_owned).into());
    let reverse = gameplay.races.iter().find(|race| race.event.as_deref() == Some("3.3.2.r")).unwrap();
    assert_eq!(roaming_entry(&gameplay, &career.blacklist, &side_won, reverse), RaceEntry::Locked);
    career.blacklist.enter_bin(2);
    assert_eq!(roaming_entry(&gameplay, &career.blacklist, &side_won, reverse), RaceEntry::Open);
}

struct Install {
    data: Arc<CareerData>,
    gameplay: Arc<nfsmw_data::gameplay::GameplayData>,
}

impl Install {
    fn race(&self, event: &str) -> &nfsmw_data::gameplay::Race {
        self.gameplay.races.iter().find(|race| race_event_id(race) == event).unwrap_or_else(|| panic!("race {event}"))
    }

    fn finish(&self, career: &mut Career, phone: &mut PhoneState, event: &str, place: u8) -> Vec<u8> {
        let race = self.race(event);
        let rewards: (Vec<RewardRecord>, bool) = (race.story.rewards.clone(), race.story.defer_rewards);
        let finished = RaceFinish {
            event,
            place,
            cash_value: race.params.cash_value,
            series_complete: false,
            rewards: Some(&rewards),
        };
        apply_race_finish(career, phone, &finished).bins_done
    }

    /// Saves the career and loads it back, as a quit to the menu and a later resume do.
    fn reload(&self, career: &mut Career) -> Career {
        let bytes = career.profile_bytes();
        Career::from_profile_bytes(&career.alias, &bytes, self.data.clone()).expect("the saved profile loads")
    }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR): installed Blacklist, races and rewards"]
fn installed_bin_15_runs_from_first_race_to_beaten_rival_across_reloads() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let install =
        Install { data: CareerData::cached(&dir).unwrap(), gameplay: nfsmw_data::gameplay::cached(&dir).unwrap() };
    let mut career = Career::new("e2e", install.data.clone(), &NewCareer::default()).unwrap();
    let mut phone = PhoneState::default();
    {
        let c = &mut career;
        enter_first_bin(&mut c.settings, &mut c.blacklist, &mut c.milestones, &mut c.traps);
    }
    assert_eq!(career.stage(), 15);
    let def = career.blacklist.bin(15).unwrap().def.clone();
    eprintln!(
        "bin 15: {} races (need {}), {} challenges, bounty {}, rival races {:?}",
        def.races.len(),
        def.races_needed,
        def.challenges_needed,
        def.bounty_needed,
        def.rival_events
    );
    assert!(def.races.len() >= def.races_needed as usize && !def.rival_events.is_empty());
    let first = def.races[0].clone();

    // A loss counts no win and pays nothing; a restart or quit applies no result at all.
    let cash = career.cash();
    assert!(install.finish(&mut career, &mut phone, &first, 4).is_empty());
    assert_eq!(career.cash(), cash, "a loss pays no race cash");
    assert!(career.blacklist.bin(15).unwrap().races_won.is_empty(), "a loss is not a win");
    assert_eq!(career.blacklist.bin(15).unwrap().state, Some(BinState::RivalLocked));
    let mut career = install.reload(&mut career);
    assert_eq!(career.stage(), 15, "the stage survives a reload");

    // Winning the needed races pays their cash and survives a reload.
    for event in def.races.iter().take(def.races_needed as usize) {
        let before = career.cash();
        install.finish(&mut career, &mut phone, event, 1);
        let paid = install.race(event).params.cash_value as u32;
        assert!(career.cash() >= before, "{event}: a win never takes cash");
        eprintln!("{event}: won, cash {before} -> {} (race value {paid})", career.cash());
    }
    let mut career = install.reload(&mut career);
    let record = career.blacklist.bin(15).unwrap();
    assert!(record.races_won.len() >= def.races_needed as usize, "won races survive a reload: {:?}", record.races_won);

    // The rival's gate also needs its challenges and bounty; the pursuit side reports those.
    for index in 0..def.challenges_needed {
        career.blacklist.challenge_passed(15, &format!("e2e-challenge-{index}"));
    }
    career.blacklist.bounty_changed(def.bounty_needed);
    assert_eq!(career.blacklist.bin(15).unwrap().state, Some(BinState::RivalUnlocked), "the rival opens");

    // A lost rival race leaves the rival standing.
    let rival = def.rival_events.clone();
    assert!(install.finish(&mut career, &mut phone, &rival[0], 2).is_empty());
    assert_eq!(career.stage(), 15);
    assert_eq!(career.rival_beaten, None);

    // Winning every rival race beats the rival, grants the gauntlet and moves the walk to bin 14.
    let before = format!("{:?}|{:?}|{}", career.markers, career.stable, career.cash());
    let mut done = Vec::new();
    for event in &rival {
        done.extend(install.finish(&mut career, &mut phone, event, 1));
    }
    assert_eq!(done, [15], "the last rival race finishes the bin");
    assert_eq!(career.stage(), 14);
    assert_eq!(career.rival_beaten, Some(15), "the safe house runs the arrival sequence next");
    let after = format!("{:?}|{:?}|{}", career.markers, career.stable, career.cash());
    let last = install.race(rival.last().unwrap());
    eprintln!("rival rewards {:?} (deferred {})", last.story.rewards, last.story.defer_rewards);
    if !last.story.rewards.is_empty() && !last.story.defer_rewards {
        assert_ne!(before, after, "the gauntlet's rewards reach the career");
    }
    if last.story.defer_rewards {
        assert_eq!(career.popups.entries().len(), last.story.rewards.len().min(6), "deferred to the markers screen");
    }
    assert!(arrival_pending(&career), "the roaming autosave waits for the arrival sequence and its markers");

    // Everything survives a final save and reload.
    let back = install.reload(&mut career);
    assert_eq!(back.stage(), 14);
    let record = back.blacklist.bin(15).unwrap();
    assert_eq!(record.state, Some(BinState::Done));
    assert_eq!(record.rival_races_won.len(), rival.len());
    assert_eq!(back.cash(), career.cash());
    assert!(back.blacklist.bin(14).unwrap().state.is_some(), "bin 14 is entered");
}

#[test]
#[ignore = "requires installed career events and road triggers"]
fn installed_career_ladder() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
    let install =
        Install { data: CareerData::cached(&dir).unwrap(), gameplay: nfsmw_data::gameplay::cached(&dir).unwrap() };
    let mut career = Career::new("ladder", install.data.clone(), &NewCareer::default()).unwrap();
    let mut phone = PhoneState::default();
    enter_first_bin(&mut career.settings, &mut career.blacklist, &mut career.milestones, &mut career.traps);
    let game = &install.gameplay;
    let mut remaining = std::collections::BTreeSet::new();
    let visible = |career: &Career| {
        let side = Default::default();
        game.races
            .iter()
            .filter(|race| roaming_entry(game, &career.blacklist, &side, race) == RaceEntry::Open)
            .map(race_event_id)
            .collect::<std::collections::BTreeSet<_>>()
    };
    for rank in (1..=15).rev() {
        let def = career.blacklist.bin(rank).unwrap().def.clone();
        let state = |c: &Career| c.blacklist.bin(rank).unwrap().state;
        assert_eq!(career.stage(), rank);
        remaining.extend(def.races.iter().cloned());
        assert_eq!(visible(&career), remaining, "entering rank {rank}");
        for event in def.races.iter().take(def.races_needed as usize) {
            assert!(install.finish(&mut career, &mut phone, event, 1).is_empty());
            remaining.remove(event);
        }
        // Seed the pursuit results, then require the save reader to reconstruct all three counters.
        seed_challenges(&mut career, rank, def.challenges_needed as usize);
        career.stable.sold.bounty = def.bounty_needed - 1;
        career = install.reload(&mut career);
        assert_eq!(state(&career), Some(BinState::RivalLocked));
        assert_eq!(visible(&career), remaining);
        career.stable.sold.bounty += 1;
        career = install.reload(&mut career);
        assert_eq!(state(&career), Some(BinState::RivalUnlocked), "rank {rank}");
        let first = &def.rival_events[0];
        remaining.insert(first.clone());
        assert_eq!(visible(&career), remaining, "unlocked rank {rank}");
        assert!(install.finish(&mut career, &mut phone, first, 2).is_empty());
        assert_eq!(visible(&career), remaining, "losing keeps the challenge");
        remaining.remove(first);
        let mut next = Some(install.race(first).key);
        for (i, event) in def.rival_events.iter().enumerate() {
            let race = install.race(event);
            assert_eq!(next, Some(race.key), "rank {rank} leg {i}");
            next = race.params.post_race_activity;
            let done = install.finish(&mut career, &mut phone, event, 1);
            if i + 1 < def.rival_events.len() {
                assert!(done.is_empty());
                assert_eq!(career.stage(), rank);
                continue;
            }
            assert_eq!(done, [rank]);
        }
        if rank > 1 {
            let cards = career.popups.entries();
            assert_eq!(cards.len(), 6, "rank {rank}");
            assert_eq!(cards.iter().filter(|r| r.part.is_some()).count(), 3, "rank {rank}");
            career.popups.clear();
        }
        assert_eq!(career.rival_beaten, (rank > 1).then_some(rank));
        assert_eq!(career.stage(), (rank - 1).max(1));
        career = install.reload(&mut career);
        assert_eq!(state(&career), Some(BinState::Done));
        assert_eq!(career.blacklist.bin(rank).unwrap().rival_races_won, def.rival_events);
    }
    assert!(career.career_completed_once());
    assert_eq!(visible(&career), remaining);
}

fn seed_challenges(career: &mut Career, rank: u8, count: usize) {
    use nfsmw_career::milestones::{MilestoneSet, MilestoneState};
    let mut entries = career.milestones.milestones().to_vec();
    let mut needed = count;
    for m in entries.iter_mut().filter(|m| m.def.bin == rank).take(count) {
        assert_eq!(m.state, MilestoneState::Active);
        m.state = MilestoneState::Complete;
        needed -= 1;
    }
    career.milestones = MilestoneSet::from_parts(entries, *career.milestones.stats(), Vec::new());
    for trap in career.traps.iter_mut().filter(|t| t.bin() == rank).take(needed) {
        trap.crossing(f32::from(trap.threshold_kmh()) + 5.0);
        assert!(trap.done());
    }
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR) and copies of careers (set NFSMW_CAREER_COPIES)"]
fn installed_old_careers_get_their_lost_messages_once() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let data = CareerData::cached(&dir).unwrap();
    let folder = std::env::var_os("NFSMW_CAREER_COPIES").expect("set NFSMW_CAREER_COPIES");
    let mut seen = 0;
    for entry in std::fs::read_dir(folder).unwrap().flatten() {
        let name = entry.file_name().into_string().unwrap();
        let Ok(bytes) = std::fs::read(entry.path().join(&name)) else { continue };
        let old = nfsmw_career::save::ProfileSave::parse(&bytes).unwrap().settings().unwrap().sms;
        let mut career = Career::from_profile_bytes(&name, &bytes, data.clone()).unwrap();
        let sms = career.settings.sms.clone();
        let filed: Vec<_> = (0..150).filter(|&i| old.slots[i].state == 0 && sms.slots[i].state != 0).collect();
        eprintln!("CAREER {name} stage {} rings {:?} filed {filed:?}", career.stage(), sms.pending());
        for (before, after) in old.slots.iter().zip(&sms.slots) {
            assert!(
                before == after || before.sequence == 0 && before.state == 0,
                "{name}: {before:?} became {after:?}"
            );
        }
        let again = Career::from_profile_bytes(&name, &career.profile_bytes(), data.clone()).unwrap();
        assert_eq!(again.settings.sms, sms, "{name}: a second load changes nothing");
        seen += 1;
    }
    assert!(seen > 0, "no careers in the folder");
}

#[test]
#[ignore = "needs the game (set NFSMW_GAME_DIR): installed Blacklist requirements"]
fn installed_heat_steps_come_while_the_rival_is_still_locked() {
    let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("set NFSMW_GAME_DIR")).unwrap();
    let data = CareerData::cached(&dir).unwrap();
    for number in [7, 2] {
        let bin = data.bins.iter().find(|bin| bin.number == number).unwrap();
        eprintln!("rank {number}: {} races needed", bin.races_needed);
        assert!(bin.races_needed > 4, "rank {number}");
    }
}
