//! The race of a road marker for a look that lays it out itself (`MenuStyle::Event`, `ui/theme/custom/menu/event.rs`).

use super::{ACCEPT, DECLINE, RaceRow, game_text, race, records, text};
use crate::frontend::career_screens::rep_sheets::page::fact;
use crate::frontend::logic::Cx;
use crate::i18n::t;
use crate::ui::UiAssets;
use crate::ui::theme::{
    CarFact, DEFAULT_ASPECT, MenuEntry, MenuIcon, MenuList, MenuStyle, MenuValue, PartCard, PartRow,
};

/// What the page says, made once when it opens.
pub(super) struct Preview {
    pub accept: bool,
    answers: [String; 2],
    facts: Vec<CarFact>,
}

/// What is known of `row`: the race itself, then the player's best on it. A race never driven says so.
fn facts(row: &RaceRow, metric: bool) -> Vec<CarFact> {
    let length = text::length_text(row.length, metric, &game_text(text::unit_label(metric)));
    let mut facts = vec![
        fact(race::LAPS_LABEL, row.laps.to_string()),
        fact(race::DISTANCE_LABEL, length),
        fact(race::POLICE_LABEL, race::police_text(row)),
    ];
    let (average, top) = (row.score.average_speed_kmh(), row.score.top_speed_kmh());
    let time = row.time();
    if time.is_none() && average.is_none() && top.is_none() {
        facts.push(fact(race::BEST_LABEL, t!("menus-event-no-time")));
        return facts;
    }
    let unit = game_text(if metric { race::KPH_LABEL } else { race::MPH_LABEL });
    let speed = |kmh: f32| format!("{:.0} {unit}", if metric { kmh } else { kmh * race::KMH_TO_MPH });
    facts.extend(time.map(|time| fact(race::BEST_LABEL, records::time_text(Some(time)))));
    facts.extend(average.map(|kmh| fact(race::AVERAGE_LABEL, speed(kmh))));
    facts.extend(top.map(|kmh| fact(race::TOP_LABEL, speed(kmh))));
    facts
}

/// The words on the button `name` of the package.
fn caption(cx: &Cx, name: u32) -> Option<String> {
    let button = cx.object(name)?;
    let tree = cx.rt.tree(cx.package);
    let under = |at: usize| {
        let mut up = Some(at);
        while let Some(i) = up {
            if i == button.index {
                return true;
            }
            up = tree.nodes.get(i).and_then(|node| node.parent);
        }
        false
    };
    tree.nodes.iter().filter(|node| under(node.index)).find_map(|node| node.text.as_deref()).map(str::to_owned)
}

impl Preview {
    pub(super) fn of(row: &RaceRow, metric: bool, cx: &Cx) -> Self {
        let said = |text: Option<String>, ours: String| text.filter(|text| !text.trim().is_empty()).unwrap_or(ours);
        let answers = [
            said(caption(cx, ACCEPT), t!("menus-event-accept")),
            said(caption(cx, DECLINE), t!("menus-event-decline")),
        ];
        Self { accept: false, answers, facts: facts(row, metric) }
    }

    pub(super) fn list(&self, row: &RaceRow, assets: &UiAssets) -> MenuList {
        let shown = row.map != 0 && assets.texture(row.map).is_some();
        let card = PartCard {
            name: race::track_name(&row.event),
            lines: vec![game_text(text::mode_label(row.kind))],
            wallet: vec![fact(race::CASH_LABEL, crate::i18n::fmt::grouped(i64::from(row.cash)))],
            price: self.facts.clone(),
            map: shown.then(|| MenuIcon { texture: row.map, uv: row.crop.uv() }),
            ..PartCard::default()
        };
        let selected = usize::from(!self.accept);
        let icon = MenuIcon { texture: text::mode_icon(row.kind), uv: [0.0, 0.0, 1.0, 1.0] };
        let mut card = Some(Box::new(card));
        let entries = self.answers.iter().enumerate().map(|(i, answer)| MenuEntry {
            value: MenuValue::Part(PartRow { card: card.take_if(|_| i == selected), ..PartRow::default() }),
            icon: (i == 0).then_some(icon),
            ..MenuEntry::plain(answer.clone(), true)
        });
        MenuList {
            title: String::new(),
            message: String::new(),
            entries: entries.collect(),
            selected,
            first: 0,
            hints: Vec::new(),
            style: MenuStyle::Event,
            nudge: None,
            scroll: 0.0,
            aspect: DEFAULT_ASPECT,
        }
    }
}

#[cfg(test)]
mod tests {
    use nfsmw_career::settings::NodeState;
    use nfsmw_data::gameplay::RaceType;

    use super::super::super::Status;
    use super::*;
    use crate::frontend::challenge_series::Crop;

    fn sprint(score: NodeState) -> RaceRow {
        RaceRow {
            event: "15.2.1".into(),
            kind: RaceType::Sprint,
            boss: false,
            status: Status::Open,
            cash: 1500,
            cops: true,
            score,
            laps: 1,
            length: 3_400.0,
            map: 0,
            crop: Crop::WHOLE,
        }
    }

    #[test]
    fn a_race_never_driven_says_so_and_shows_no_zeroes() {
        let facts = facts(&sprint(NodeState::default()), true);
        assert_eq!(facts.len(), 4);
        assert_eq!(facts[3].value, "No time yet");
        assert!(facts.iter().all(|fact| !fact.value.starts_with("0")), "{facts:?}");
    }

    #[test]
    fn a_race_driven_before_has_the_time_and_both_speeds() {
        let score = NodeState { best: 83.5_f32.to_bits(), a: 6_000, b: 4_000, ..NodeState::default() };
        let facts = facts(&sprint(score), true);
        assert_eq!(facts.len(), 6);
        assert!(facts[4].value.starts_with("144") && facts[5].value.starts_with("216"), "{facts:?}");
    }

    #[test]
    fn the_selected_answer_has_the_card() {
        let answers = ["Accept".to_owned(), "Decline".to_owned()];
        for accept in [true, false] {
            let page = Preview { accept, answers: answers.clone(), facts: Vec::new() };
            let list = page.list(&sprint(NodeState::default()), &UiAssets::empty());
            assert_eq!(list.selected, usize::from(!accept));
            let cards = list.entries.iter().map(|entry| match &entry.value {
                MenuValue::Part(row) => row.card.is_some(),
                _ => false,
            });
            assert_eq!(cards.collect::<Vec<_>>(), [accept, !accept]);
        }
    }
}
