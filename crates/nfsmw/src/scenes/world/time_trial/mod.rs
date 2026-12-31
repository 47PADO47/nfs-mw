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
use crate::viewer::{PhotoKind, TrialResult};
pub(super) use model::Model;
use notice::Notice;
use sample::Sample;
use std::path::Path;
use store::{Key, Look, Record, Slot};
pub(crate) use store::{Times, times};

pub(super) struct Trial {
    target: Ghost,
    bests: Times,
    reference: Option<Record>,
    playback: Vec<Sample>,
    record: Record,
    recording: Vec<Sample>,
    segments: usize,
    notice: Option<Notice>,
    pub photo: Option<PhotoKind>,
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
        Some(Box::new(Trial::new(store::root().as_deref(), key, look, target, segments)))
    }
}

impl Trial {
    fn new(root: Option<&Path>, key: Key, look: Look, target: Ghost, segments: usize) -> Self {
        let bests = root.map(|root| store::bests(root, &key)).unwrap_or_default();
        let load = |who: &Key, slot| store::load(root?, who, slot, target != Ghost::Off);
        let selected = match target {
            Ghost::LastRun => load(&key, Slot::Last),
            Ghost::CarBest => load(&key, Slot::Best),
            Ghost::PersonalBest | Ghost::Off => bests.overall.as_ref().and_then(|(_, car)| {
                let fastest = Key { car: car.clone(), ..key.clone() };
                load(&fastest, Slot::Best)
            }),
        };
        let (reference, playback) = match selected {
            Some((r, frames)) => (Some(r), frames),
            None => (None, Vec::new()),
        };
        Self {
            target,
            bests,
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
            (Some(reference), Ghost::CarBest) => TrialTarget::CarBest(reference.seconds),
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
        self.finish_in(store::root().as_deref(), time);
    }

    fn finish_in(&mut self, root: Option<&Path>, time: f32) {
        self.record.seconds = time;
        let overall = self.bests.overall_time();
        let improved = self.bests.car.is_none_or(|best| time < best);
        let saved = match (self.invalid, root) {
            (false, Some(root)) if time > 0. && time <= 7200. => {
                let save = |slot| match store::save(root, &self.record, slot, &self.recording) {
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
        let (result, previous) = if !saved {
            (TrialResult::Unsaved, None)
        } else if overall.is_none_or(|best| time < best) {
            (TrialResult::PersonalBest, overall)
        } else if improved {
            (TrialResult::CarBest, self.bests.car)
        } else {
            (TrialResult::Finished, overall)
        };
        let delta_ms = previous.map(|best| ((time - best) * 1000.0).round() as i32);
        let photo = PhotoKind::TimeTrial { result, delta_ms };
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
    fn targets_and_finish_records_follow_the_track_across_cars() {
        use crate::hud::TrialTarget;
        use TrialResult::{CarBest, Finished, PersonalBest};
        let root =
            std::env::temp_dir().join(format!("trial-cars-{}-{:?}", std::process::id(), std::thread::current().id()));
        let start = |car: &str, target, laps| {
            let key = Key { track: "track".into(), laps, car: car.into() };
            let look = Look { setup: format!("paint-{car}"), preset: None };
            Trial::new(Some(&root), key, look, target, 4)
        };
        let finish = |car, target, time, result, delta_ms| {
            let mut trial = start(car, target, 1);
            trial.recording.push(sample::tests::frame(0.));
            trial.cross(time / 4., 25.);
            trial.finish_in(Some(&root), time);
            assert_eq!(trial.photo, Some(PhotoKind::TimeTrial { result, delta_ms }));
            trial.photo.unwrap().trial_summary().unwrap()
        };
        assert_eq!(start("A", Ghost::LastRun, 1).hud_target(), TrialTarget::FirstRun);
        assert_eq!(finish("A", Ghost::Off, 60., PersonalBest, None).0, "New Personal Best");
        let mut missing = start("B", Ghost::CarBest, 1);
        missing.cross(14., 25.);
        assert_eq!(missing.hud_target(), TrialTarget::FirstRun);
        assert!(missing.playback.is_empty() && missing.notice.is_none());
        let first = finish("B", Ghost::CarBest, 80., CarBest, None);
        assert_eq!(first, ("New Best With This Car".to_owned(), None));
        let better = finish("B", Ghost::PersonalBest, 78., CarBest, Some(-2000));
        assert_eq!(better.1.as_deref(), Some("-2.00 s"));
        finish("B", Ghost::Off, 82., Finished, Some(22000));
        for (target, car, hud, split) in [
            (Ghost::default(), "A", TrialTarget::PersonalBest(60.), 15.),
            (Ghost::Off, "A", TrialTarget::PersonalBest(60.), 15.),
            (Ghost::CarBest, "B", TrialTarget::CarBest(78.), 19.5),
            (Ghost::LastRun, "B", TrialTarget::LastRun(82.), 20.5),
        ] {
            let trial = start(if target == Ghost::LastRun { "A" } else { "B" }, target, 1);
            assert_eq!(trial.hud_target(), hud);
            let record = trial.reference.unwrap();
            assert_eq!(record.key.car, car);
            assert_eq!(record.look.setup, format!("paint-{car}"));
            assert_eq!(record.splits, [split]);
            assert_eq!(trial.playback.is_empty(), target == Ghost::Off);
            assert_eq!(start("B", target, 2).hud_target(), TrialTarget::FirstRun);
        }
        finish("B", Ghost::LastRun, 59., PersonalBest, Some(-1000));
        assert_eq!(start("A", Ghost::PersonalBest, 1).hud_target(), TrialTarget::PersonalBest(59.));
        assert_eq!(start("B", Ghost::CarBest, 1).hud_target(), TrialTarget::CarBest(59.));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn split_crossings_are_once_only_even_after_a_reset_or_a_skipped_percent() {
        let key = Key { track: "synthetic".into(), laps: 3, car: "synthetic".into() };
        let look = Look { setup: String::new(), preset: None };
        let mut trial = Trial::new(None, key, look, Ghost::Off, 6);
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
