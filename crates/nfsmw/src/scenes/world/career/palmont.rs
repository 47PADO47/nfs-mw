//! Palmont's own progress in the world (`docs/specs/palmont-progress.md`): races started at their places in the city, what a
//! win counts and pays, and the messages of the story while the player drives there. The Blacklist hears nothing of it.

use nfsmw_data::gameplay::Race;
use nfsmw_data::world::carbon::is_in_city;

use super::phone::flush_context;
use crate::career::{CareerRequest, race_has_event};
use crate::palmont::drivers::Range;
use crate::palmont::progress::Progress;
use crate::palmont::story::{Duel, Next, story};
use crate::palmont::{is_ours, mail};
use crate::scenes::world::WorldScene;
use crate::scenes::world::race::{RaceOptions, RaceSession};

/// Seconds between two looks at what comes next.
const LOOK: f32 = 1.0;
/// The stage of the first rival: one less for each rival beaten.
const FIRST_RIVAL: u8 = 15;

/// The story of Palmont between two frames.
#[derive(Default)]
pub(in crate::scenes::world) struct Watch {
    /// Seconds of quiet driving in the city before the next look; `None` outside it.
    quiet: Option<f32>,
    /// The duel that waits at its race.
    duel: Option<(&'static str, &'static Duel)>,
}

impl WorldScene {
    /// How a race of Palmont started on the street is run; `None` for the game's own races.
    pub(in crate::scenes::world) fn palmont_race_options(&self, name: &str) -> Option<RaceOptions> {
        let data = self.gameplay.as_ref()?;
        let race = data.race_named(name)?;
        race.event.as_deref().filter(|event| is_ours(event))?;
        let street = story().race;
        let career = self.career.handle.with(|career| (career.stage(), career.settings.adaptive_difficulty()));
        let drivers = |skill: Range| Some(skill.drivers(data, career));
        Some(match self.career.palmont.duel.filter(|_| self.palmont_duel_at(race)) {
            Some((chapter, duel)) => RaceOptions {
                opponents: Some(1),
                drivers: drivers(duel.skill),
                catch_up: Some(true),
                heat: Some(duel.heat),
                duel: Some((chapter, duel)),
                ..RaceOptions::default()
            },
            None => RaceOptions {
                opponents: Some(street.opponents),
                drivers: drivers(street.skill),
                catch_up: Some(true),
                ..RaceOptions::default()
            },
        })
    }

    /// Whether a duel of the story waits at the start of `race`.
    pub(in crate::scenes::world) fn palmont_duel_at(&self, race: &Race) -> bool {
        self.career.palmont.duel.is_some_and(|(_, duel)| race_has_event(race, &duel.race))
    }

    /// Notes a finished race of Palmont and pays its win to the career being played. Returns what it paid; `None` for the
    /// game's own races.
    pub(in crate::scenes::world) fn palmont_race_finished(&mut self, session: &RaceSession) -> Option<u32> {
        if !is_ours(&session.event) || session.options.demo {
            return None;
        }
        let result = session.result.as_ref()?;
        let time = result.time;
        // A race alone is no win.
        let won = result.place == 1 && result.racers > 1 && time.is_some();
        let duel = session.options.duel.filter(|_| won);
        let pays = self.career.handle.is_active();
        let first = Progress::earn(|progress| {
            let race = progress.finish(&session.event, won, time, pays);
            (race, duel.is_some_and(|(chapter, _)| progress.win_duel(chapter)))
        });
        self.career.palmont.duel = None;
        let (first_on_race, first_duel) = first?;
        if !won {
            return Some(0);
        }
        let pay = story().pay;
        let cash = match duel.filter(|_| first_duel) {
            Some((_, duel)) => duel.cash,
            None if first_on_race => pay.first_win,
            None => pay.win,
        };
        let paid = self.career.handle.with(|career| {
            let cash = story().pays(cash, FIRST_RIVAL.saturating_sub(career.stage()));
            career.settings.add_cash(cash);
            cash
        });
        log::info!("Palmont: {} won, {} paid", session.event, paid.unwrap_or(0));
        Some(paid.unwrap_or(0))
    }

    /// The story while the player drives in the city: its messages, one at a time, when the career's phone is quiet. Runs
    /// after the career's own messages of the frame.
    pub(super) fn palmont_story(&mut self, dt: f32) {
        let pace = story().pace;
        let here = crate::carbon_city::joined()
            && self.players.lead().is_some_and(|drive| is_in_city(drive.position().truncate().to_array()));
        if !here || self.in_prologue() {
            self.career.palmont = Watch::default();
            return;
        }
        let quiet = self.career.palmont.quiet.get_or_insert(pace.arrival);
        let phone = &self.career.phone;
        let waiting = self.career.handle.with(|career| phone.is_waiting(&career.settings.sms)).unwrap_or_default();
        if waiting || phone.call_active || !self.career.requests.is_empty() {
            *quiet = pace.career;
            return;
        }
        *quiet -= dt;
        if *quiet > 0.0 || !flush_context(&self.phone_facts()).can_show() {
            return;
        }
        self.career.palmont.quiet = Some(LOOK);
        let Some(progress) = Progress::load() else { return };
        let next = story().next(&progress);
        self.career.palmont.duel = match next {
            Next::Duel(chapter, duel) => Some((chapter, duel)),
            _ => None,
        };
        let Next::Message(message) = next else { return };
        let (Some(id), Some(())) = (mail::number(&message.id), Progress::note(|p| p.deliver(&message.id))) else {
            return;
        };
        log::info!("Palmont: the message {} arrives", message.id);
        crate::audio::menu::request_engage();
        self.career.palmont.quiet = Some(pace.gap);
        self.career.requests.push_back(CareerRequest::Sms { id });
    }
}
