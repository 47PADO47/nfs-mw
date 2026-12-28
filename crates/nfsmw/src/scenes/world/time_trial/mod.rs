//! Single-player Custom Race time trials. Only the player's completed run can
//! replace a record. Playback is a presentation layer with no simulated actor.
mod model;
mod notice;
mod sample;
mod store;

use blackbox_race::{Course, Phase, Race};
use nfsmw_data::gameplay::{self, RaceType};

use super::{RaceOptions, WorldScene};
use crate::frontend::custom_race::settings::Ghost;
use crate::garage::presets;
pub(super) use model::Model;
use notice::Notice;
use sample::Sample;
use store::{Key, Look, Record, Slot};
pub(crate) use store::{Times, times};

pub(super) struct Trial {
    target: Ghost,
    best: Option<f32>,
    reference: Option<Record>,
    playback: Vec<Sample>,
    record: Record,
    recording: Vec<Sample>,
    segments: usize,
    notice: Option<Notice>,
    pub photo: Option<crate::viewer::PhotoKind>,
    invalid: bool,
    setup: Option<(nfsmw_data::car::physics::PerformancePackage, nfsmw_data::car::physics::tuning::TuningSelection)>,
    step: f32,
}

fn request(options: &RaceOptions, kind: Option<RaceType>, racers: usize) -> Option<Ghost> {
    if options.career
        || options.demo
        || !options.from_menu
        || racers != 1
        || !matches!(kind, Some(RaceType::Sprint | RaceType::Circuit))
    {
        return None;
    }
    options.time_trial
}

impl WorldScene {
    pub(super) fn begin_trial(
        &self,
        race: &gameplay::Race,
        options: &RaceOptions,
        course: &Course,
        racers: usize,
    ) -> Option<Box<Trial>> {
        let target = request(options, race.race_type, racers)?;
        let key = Key { track: race.name.clone(), laps: course.laps, car: self.last_car.to_ascii_uppercase() };
        let look =
            Look { preset: self.drive_preset.clone(), setup: presets::encode(self.garage.worn()).unwrap_or_default() };
        let segments = match race.race_type {
            Some(RaceType::Circuit) => 2 * course.laps as usize,
            _ => 4,
        };
        Some(Box::new(Trial::new(key, look, target, segments)))
    }
}

impl Trial {
    fn new(key: Key, look: Look, mut target: Ghost, segments: usize) -> Self {
        let root = store::root();
        let load = |slot, play| store::load(root.as_deref()?, &key, slot, play);
        let last = match target {
            Ghost::LastRun => load(Slot::Last, true),
            _ => None,
        };
        let best = load(Slot::Best, last.is_none() && target != Ghost::Off);
        let seconds = best.as_ref().map(|(r, _)| r.seconds);
        if last.is_none() && target == Ghost::LastRun {
            target = Ghost::PersonalBest
        }
        let (reference, playback) = match last.or(best) {
            Some((r, frames)) => (Some(r), frames),
            None => (None, Vec::new()),
        };
        Self {
            target,
            best: seconds,
            reference,
            playback,
            record: Record { key, look, seconds: 0., splits: Vec::new(), checksum: 0 },
            recording: Vec::new(),
            segments,
            notice: None,
            photo: None,
            invalid: false,
            setup: None,
            step: 0.,
        }
    }

    pub fn tick(&mut self, world: &WorldScene, race: &Race, dt: f32) {
        let Some(drive) = world.players.lead() else {
            self.invalid = true;
            return;
        };
        let testing = &world.extra.testing;
        self.invalid |= testing.unlimited_nos
            || testing.unlimited_breaker
            || !self.record.key.car.eq_ignore_ascii_case(&drive.car_name)
            || *self.setup.get_or_insert((drive.performance, drive.tuning)) != (drive.performance, drive.tuning);
        if !matches!(race.phase(), Phase::Racing | Phase::Over) {
            return;
        }
        let time = race.elapsed();
        self.step = dt;
        if self.recording.len() >= sample::LIMIT || time > 7200. {
            self.invalid = true;
            return;
        }
        if self.recording.last().is_none_or(|s| s.time < time) {
            self.recording.push(Sample::capture(time, drive, self.recording.last()));
        }
        self.cross(time, race.racers()[0].percent);
    }

    pub fn hud_target(&self) -> crate::hud::TrialTarget {
        use crate::hud::TrialTarget;
        match (&self.reference, self.target) {
            (None, _) => TrialTarget::FirstRun,
            (Some(reference), Ghost::LastRun) => TrialTarget::LastRun(reference.seconds),
            (Some(reference), _) => TrialTarget::PersonalBest(reference.seconds),
        }
    }

    fn cross(&mut self, time: f32, percent: f32) {
        let passed = (percent * self.segments as f32 / 100.) as usize;
        while self.record.splits.len() < passed.min(self.segments - 1) {
            let index = self.record.splits.len();
            self.record.splits.push(time);
            if let Some(&other) = self.reference.as_ref().and_then(|r| r.splits.get(index)) {
                self.notice = Some(Notice::split(self.target, time, other));
            }
        }
    }

    pub fn finish(&mut self, time: f32) {
        self.record.seconds = time;
        let improved = self.best.is_none_or(|best| time < best);
        let saved = match (self.invalid, store::root()) {
            (false, Some(root)) if time > 0. && time <= 7200. => {
                let save = |slot| match store::save(&root, &self.record, slot, &self.recording) {
                    Ok(()) => true,
                    Err(error) => {
                        log::warn!("time trial: cannot save {slot:?}: {error:#}");
                        false
                    }
                };
                let best_saved = !improved || save(Slot::Best);
                save(Slot::Last) && best_saved
            }
            _ => false,
        };
        let delta_ms = self.best.map(|best| ((time - best) * 1000.0).round() as i32);
        let photo = crate::viewer::PhotoKind::TimeTrial { saved, delta_ms };
        self.photo = Some(photo);
        self.notice = Notice::finish(time, photo);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::frontend::custom_race::{Mode, settings::Settings};

    #[test]
    fn only_a_solo_custom_sprint_or_circuit_can_start_a_time_trial() {
        let settings = Settings { time_trial: true, laps: 3, ..Default::default() };
        let mut options = settings.race_options(Mode::Circuit);
        options.from_menu = true;
        let kind = Some(RaceType::Circuit);
        assert_eq!(request(&options, kind, 1), Some(Ghost::PersonalBest));
        assert_eq!(options.laps, Some(3));
        assert_eq!((options.opponents, options.traffic, options.heat), (Some(0), Some(0), Some(0)));
        assert_eq!(request(&options, kind, 2), None);
        assert_eq!(request(&options, Some(RaceType::Knockout), 1), None);
        assert_eq!(settings.split_options(Mode::Circuit).time_trial, None);
        assert_eq!(settings.race_options(Mode::Drag).time_trial, None);
        options.career = true;
        assert_eq!(request(&options, kind, 1), None);
        assert_eq!(RaceOptions::default().time_trial, None);
    }

    #[test]
    fn split_crossings_are_once_only_even_after_a_reset_or_a_skipped_percent() {
        let key = Key { track: "synthetic".into(), laps: 3, car: "synthetic".into() };
        let look = Look { setup: String::new(), preset: None };
        let mut trial = Trial::new(key, look, Ghost::Off, 6);
        trial.reference = Some(Record { splits: vec![10., 20., 30., 40., 50.], ..trial.record.clone() });
        trial.cross(9., 17.);
        assert!(trial.notice.as_ref().unwrap().ahead());
        trial.cross(11., 5.);
        trial.cross(15., 18.);
        trial.cross(22., 35.);
        assert!(!trial.notice.as_ref().unwrap().ahead());
        trial.cross(60., 100.);
        assert_eq!(trial.record.splits, [9., 22., 60., 60., 60.]);
    }
}
