//! Personal gaps use the ordinary race message group and its split scripts.
use super::super::race::{Stage, next_banner_serial};
use super::{Ghost, WorldScene, store};
use crate::hud::{Message, MessageKind};
use crate::i18n::t;
use crate::viewer::{PhotoKind, TrialResult};

pub(super) struct Notice {
    message: Message,
    until: f32,
}

impl Notice {
    fn new(title: String, value: String, ahead: Option<bool>, until: f32) -> Self {
        let kind = ahead.map_or(MessageKind::Line, |ahead| MessageKind::Split { ahead });
        let message = Message::of(next_banner_serial(), format!("{title}\n{value}"), kind);
        Self { message, until }
    }

    pub(super) fn split(target: Ghost, time: f32, other: f32) -> Self {
        let delta = time - other;
        let title = match target {
            Ghost::CarBest => t!("hud-trial-vs-car"),
            Ghost::LastRun => t!("hud-trial-vs-last"),
            _ => t!("hud-trial-vs-best"),
        };
        Self::new(title, format!("{delta:+.2}"), (delta != 0.).then_some(delta < 0.), time + 3.2)
    }

    pub(super) fn finish(time: f32, photo: PhotoKind) -> Option<Self> {
        let (title, gap) = photo.trial_summary()?;
        let PhotoKind::TimeTrial { result, delta_ms } = photo else { return None };
        let mut value = store::time_text(Some(time));
        if let Some(gap) = gap {
            value.push_str("   ");
            value.push_str(&gap);
        }
        let ahead = delta_ms.filter(|ms| result != TrialResult::Unsaved && *ms != 0).map(|ms| ms < 0);
        Some(Self::new(title, value, ahead, f32::INFINITY))
    }

    #[cfg(test)]
    pub(super) fn ahead(&self) -> bool {
        self.message.kind == MessageKind::Split { ahead: true }
    }
}

impl WorldScene {
    pub(in crate::scenes::world) fn trial_message(&self) -> Option<Message> {
        let race = self.race.as_ref()?;
        let notice = race.trial.as_ref()?.notice.as_ref()?;
        if !matches!(race.stage, Stage::Running | Stage::Results { .. }) {
            return None;
        }
        (race.engine.as_ref()?.elapsed() < notice.until).then(|| notice.message.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn personal_best_is_only_announced_on_a_saved_improvement() {
        let finish =
            |delta_ms, result| Notice::finish(57.5, PhotoKind::TimeTrial { result, delta_ms }).unwrap().message;
        let improved = finish(Some(-2500), TrialResult::PersonalBest);
        assert!(improved.text.starts_with("New Personal Best\n"));
        assert!(improved.text.contains("-2.50"));
        assert!(finish(Some(0), TrialResult::Finished).text.starts_with("Time Trial\n"));
        assert!(finish(None, TrialResult::Unsaved).text.starts_with("Time Not Saved\n"));
        let last = Notice::split(Ghost::LastRun, 12., 11.);
        assert_eq!(last.message.text, "vs. Last Run\n+1.00");
        assert_eq!(last.message.kind, MessageKind::Split { ahead: false });
        assert_ne!(last.message.serial, improved.serial);
    }
}
