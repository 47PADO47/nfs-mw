//! The photo as a look with a page of its own shows it (`MenuStyle::Photo`): the figures the package writes on its print,
//! told apart into the one that counts and the facts beside it.

use super::*;
use crate::ui::Text;
use crate::ui::theme::{DEFAULT_ASPECT, Headline, MenuEntry, MenuStyle, MenuValue};

/// The game's words: "Winner", "Speed", the speed trap's "Clocked in at:" and its camera's name.
const WINNER: u32 = 0x5DFB_6667;
const SPEED: u32 = 0x5027_C4A5;
const TOTAL_SPEED: u32 = 0x7F54_569D;
const CLOCKED: u32 = 0x6CD9_F8BE;
const CAMERA: u32 = 0x9263_3CB9;

/// A game word without the colon and the space it may end with.
fn word(label: u32) -> String {
    Text::Game(label).show().trim_end().trim_end_matches(':').trim_end().to_owned()
}

impl PhotoLogic {
    fn unit(&self) -> String {
        Text::Game(match self.units {
            SpeedUnits::Metric => KPH_LABEL,
            SpeedUnits::Imperial => MPH_LABEL,
        })
        .show()
    }

    /// The entry with the speed trap's speed and the bounty it paid.
    fn trap(&self) -> MenuEntry {
        let bounty = grouped(i64::from(self.photo.bounty));
        let paid = blackbox_text::printf::fill(&Text::Game(BOUNTY_TEMPLATE).show(), &[bounty.as_str()]);
        // The template is one line ("Bounty: 1,000"): its word over its figure.
        let fact = match paid.split_once(':') {
            Some((name, value)) => (name.trim().to_owned(), value.trim().to_owned()),
            None => (String::new(), paid),
        };
        let headline = Headline {
            figure: speed_number(self.photo.speed, self.units),
            of: self.unit(),
            facts: vec![fact],
            ..Headline::default()
        };
        MenuEntry { value: MenuValue::Headline(headline), ..MenuEntry::plain(word(CLOCKED), true) }
    }

    /// The entry with a won race's time, or its total speed, and what goes with it.
    fn win(&self) -> MenuEntry {
        let photo = &self.photo;
        let mut headline = Headline { won: true, ..Headline::default() };
        let label = match photo.kind {
            PhotoKind::TimeTrial { result, .. } => {
                headline.figure = crate::frontend::custom_race::records::time_text(Some(photo.time));
                if let Some((_, Some(gap))) = photo.kind.trial_summary() {
                    let against = match result {
                        crate::viewer::TrialResult::CarBest => t!("hud-trial-vs-car"),
                        _ => t!("hud-trial-vs-best"),
                    };
                    headline.facts.push((against, gap));
                }
                t!("options-time-trial")
            }
            PhotoKind::SpeedTotal => {
                headline.figure = speed_number(photo.speed, self.units);
                headline.of = self.unit();
                word(TOTAL_SPEED)
            }
            _ => {
                headline.figure = race_clock(photo.time).trim().to_owned();
                headline.facts.push((word(SPEED), speed(photo.speed, self.units)));
                word(WINNER)
            }
        };
        if self.group() == TOLL_BOOTH_GROUP {
            headline.facts.push((t!("hud-strip-time"), format!("+{}", race_clock(photo.time_left).trim())));
        }
        if photo.cash > 0 {
            headline.facts.push((word(CASH_WORD), grouped(i64::from(photo.cash))));
        }
        MenuEntry { value: MenuValue::Headline(headline), ..MenuEntry::plain(label, true) }
    }

    pub(super) fn page(&self) -> MenuList {
        let trap = self.photo.kind == PhotoKind::SpeedTrap;
        let (title, message, entry) = match trap {
            true => (String::new(), Text::Game(CAMERA).show(), self.trap()),
            false => {
                let title = self.photo.kind.trial_summary().map_or_else(|| word(WINNER), |(title, _)| title);
                (title, String::new(), self.win())
            }
        };
        MenuList {
            title,
            message,
            entries: vec![entry],
            selected: 0,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Photo,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn shown(photo: PhotoReport) -> Headline {
        let logic = PhotoLogic { listed: true, faded: true, ..PhotoLogic::for_trap(photo) };
        let page = logic.list(&UiAssets::empty()).expect("a page");
        match &page.entries[0].value {
            MenuValue::Headline(headline) => headline.clone(),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn time_trial_photo_keeps_the_improvement_and_ordinary_photos_have_no_delta() {
        let kind = PhotoKind::TimeTrial { result: crate::viewer::TrialResult::PersonalBest, delta_ms: Some(-2360) };
        let photo = PhotoReport { kind, time: 72.45, cash: 0, ..PhotoReport::sample() };
        let logic = PhotoLogic::for_race(photo, RaceReport::sample());
        assert_eq!(logic.page().title, "New Personal Best");
        let headline = shown(photo);
        assert_eq!(headline.figure, "1:12.45");
        assert_eq!(headline.facts[0].1, "-2.36 s");
        let kind = PhotoKind::TimeTrial { result: crate::viewer::TrialResult::CarBest, delta_ms: Some(-820) };
        let car = shown(PhotoReport { kind, ..photo });
        assert_eq!(car.facts[0], ("vs. Best With This Car".to_owned(), "-0.82 s".to_owned()));
        assert!(PhotoKind::Sprint.trial_summary().is_none());
    }

    #[test]
    fn a_win_leads_with_its_time_and_a_speed_race_with_its_speed() {
        let photo = PhotoReport { time: 80.5, speed: 50.0, cash: 1200, picture: None, ..PhotoReport::sample() };
        let race = shown(PhotoReport { kind: PhotoKind::Sprint, ..photo });
        assert_eq!(race.figure, "1:20.50");
        assert_eq!(race.facts.last().map(|fact| fact.1.as_str()), Some("1,200"));
        let total = shown(PhotoReport { kind: PhotoKind::SpeedTotal, ..photo });
        assert_eq!(total.figure, "180");
        let unpaid = shown(PhotoReport { kind: PhotoKind::Sprint, cash: 0, ..photo });
        assert_eq!(unpaid.facts.len(), 1, "no line for no prize");
        let toll = shown(PhotoReport { kind: PhotoKind::Tollbooth, time_left: 12.0, ..photo });
        assert!(toll.facts.iter().any(|fact| fact.1 == "+12.00"), "{:?}", toll.facts);
    }

    #[test]
    fn the_page_waits_for_the_photo_to_be_taken() {
        let early = PhotoLogic { listed: true, ..PhotoLogic::for_trap(PhotoReport::sample()) };
        assert!(!early.vertical() && early.list(&UiAssets::empty()).is_none());
    }

    #[test]
    fn a_speed_trap_shows_the_speed_and_names_the_camera() {
        let photo = PhotoReport { kind: PhotoKind::SpeedTrap, speed: 50.0, bounty: 5000, ..PhotoReport::sample() };
        let logic = PhotoLogic { listed: true, faded: true, ..PhotoLogic::for_trap(photo) };
        assert!(logic.page().title.is_empty());
        assert_eq!(logic.page().message, Text::Game(CAMERA).show());
        assert_eq!(shown(photo).figure, "180");
    }
}
