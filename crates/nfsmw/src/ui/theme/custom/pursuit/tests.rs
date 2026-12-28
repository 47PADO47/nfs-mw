//! Tests for the pursuit layout: the panel absent without a running chase, the cooldown bar only in Cooldown, the
//! search's last sighting, the detail levels and `pursuit_info`, and the end cards' timing.

use std::sync::Arc;

use blackbox_pursuit::EndReason;
use blackbox_ui::{Component, DrawList, LayoutCx, Rect};

use super::PursuitPanel;
use super::end_card::{Bounty, CARD_SECS, EndKind, card_stand, end_kind, escape_line};
use super::meter::{Gauge, lit};
use super::model::{Cops, PanelModel, Status};
use crate::hud::{
    BoardSlot, HudContext, HudState, LastKnown, MilestoneBoard, MilestoneDisplay, PoliceIntel, PursuitEndCard,
    PursuitHud, PursuitPhase, RaceHud,
};
use crate::settings::hud::HudSettings;
use crate::ui::theme::custom::feed::{CustomFeed, CustomFeedCell};
use crate::ui::theme::custom::mode::Detail;
use crate::ui::theme::custom::tokens::{CustomLook, Motion, skin};

fn chase(phase: PursuitPhase) -> HudState {
    HudState {
        pursuit_phase: phase,
        vehicle_heat: 3.4,
        career_bounty: Some(40000),
        context: HudContext { chase_bounty: Some(12500), ..HudContext::default() },
        cops_engaged: 4,
        pursuit: Some(PursuitHud {
            secs: 134.0,
            evade: 0.4,
            cops_destroyed: 2,
            cooldown: phase == PursuitPhase::Cooldown,
            ..PursuitHud::default()
        }),
        police_intel: PoliceIntel {
            last_known: Some(LastKnown { position: [0.0, 0.0], age_secs: 8.6 }),
            cost_to_state: 25000,
            ..PoliceIntel::default()
        },
        ..HudState::default()
    }
}

#[test]
fn no_running_chase_no_panel() {
    for phase in [PursuitPhase::None, PursuitPhase::Escaped, PursuitPhase::Busted] {
        assert_eq!(PanelModel::of(&chase(phase), Detail::Advanced, true), None, "{phase:?}");
    }
}

#[test]
fn each_running_phase_names_its_status() {
    assert_eq!(Status::of(PursuitPhase::Active), Some(Status::Active));
    assert_eq!(Status::of(PursuitPhase::Search), Some(Status::Search));
    assert_eq!(Status::of(PursuitPhase::Cooldown), Some(Status::Cooldown));
}

#[test]
fn the_cooldown_bar_shows_only_in_cooldown() {
    let cooldown = PanelModel::of(&chase(PursuitPhase::Cooldown), Detail::Original, true).expect("a chase");
    assert_eq!(cooldown.cooldown, Some(0.4));
    for phase in [PursuitPhase::Active, PursuitPhase::Search] {
        let model = PanelModel::of(&chase(phase), Detail::Original, true).expect("a chase");
        assert_eq!(model.cooldown, None, "{phase:?}: the meter is not up");
    }
}

#[test]
fn advanced_says_when_the_police_last_saw_the_player() {
    let seen = |phase, detail| PanelModel::of(&chase(phase), detail, true).expect("a chase").last_seen;
    assert_eq!(seen(PursuitPhase::Search, Detail::Advanced), Some(8.6));
    assert_eq!(seen(PursuitPhase::Search, Detail::Original), None, "the original's board does not say it");
    assert_eq!(seen(PursuitPhase::Active, Detail::Advanced), None, "tracking, not last known");
}

#[test]
fn the_panel_says_what_the_originals_board_says() {
    let mut hud = chase(PursuitPhase::Active);
    hud.cops_damaged = 3;
    let original = PanelModel::of(&hud, Detail::Original, true).expect("a chase");
    assert_eq!((original.heat, original.duration, original.bounty), (Some(3), Some(134.0), Some(12500)));
    assert_eq!(original.cops, Some(Cops { engaged: 4, damaged: 3, wrecked: 2 }));
    assert_eq!(original.cost_to_state, None);
    let advanced = PanelModel::of(&hud, Detail::Advanced, true).expect("a chase");
    assert_eq!(advanced.cost_to_state, Some(25000));
}

#[test]
fn pursuit_info_off_keeps_the_status_and_the_cooldown_bar() {
    let model = PanelModel::of(&chase(PursuitPhase::Cooldown), Detail::Advanced, false).expect("a chase");
    assert_eq!(model.status, Status::Cooldown);
    assert_eq!(model.cooldown, Some(0.4));
    assert_eq!((model.heat, model.duration, model.bounty, model.cost_to_state), (None, None, None, None));
}

#[test]
fn a_high_heat_escalates() {
    let mut hot = chase(PursuitPhase::Active);
    hot.vehicle_heat = 4.2;
    assert!(PanelModel::of(&hot, Detail::Original, true).expect("a chase").high_heat());
    assert!(!PanelModel::of(&chase(PursuitPhase::Active), Detail::Original, true).expect("a chase").high_heat());
}

fn end(reason: EndReason, since_end: f32) -> PursuitEndCard {
    PursuitEndCard { reason, cops_destroyed: 2, secs: 75.0, since_end }
}

#[test]
fn the_escape_card_stays_three_seconds() {
    assert_eq!(end_kind(&end(EndReason::Evaded, 0.0), false), Some(EndKind::Escaped));
    assert_eq!(end_kind(&end(EndReason::Evaded, CARD_SECS - 0.1), false), Some(EndKind::Escaped));
    assert_eq!(end_kind(&end(EndReason::Evaded, CARD_SECS), false), None, "then back to free roam");
    let motion = Motion::FULL;
    assert_eq!(card_stand(0.0, &motion).opacity, 0.0);
    assert_eq!(card_stand(1.0, &motion).opacity, 1.0);
    assert!(card_stand(CARD_SECS - 0.005, &motion).opacity < 0.1, "faded out at its end");
}

#[test]
fn the_busted_card_waits_for_the_overlay() {
    assert_eq!(end_kind(&end(EndReason::Busted, 1.0), true), None, "the overlay is the screen");
    assert_eq!(end_kind(&end(EndReason::Busted, 1.0), false), Some(EndKind::Busted));
    assert_eq!(end_kind(&end(EndReason::None, 1.0), false), None);
}

/// The nodes the panel builds for `hud` on the second of two frames a second apart.
fn panel_nodes(hud: HudState) -> usize {
    let cell = CustomFeedCell::new();
    let hud = Arc::new(hud);
    let mut panel = PursuitPanel::new(cell.clone());
    let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
    for now in [1.0, 2.0] {
        cell.set(CustomFeed {
            hud: Arc::clone(&hud),
            settings: HudSettings::default(),
            elapsed_s: now,
            ..CustomFeed::default()
        });
        panel.layout(&LayoutCx::new(&skin, now), Rect::SCREEN);
    }
    let mut out = DrawList::new();
    panel.build(&mut out);
    out.len()
}

#[test]
fn the_panel_draws_in_a_chase_and_nothing_without_one() {
    assert!(panel_nodes(chase(PursuitPhase::Active)) > 0);
    assert_eq!(panel_nodes(chase(PursuitPhase::None)), 0, "pursuit hidden when the phase is None");
    assert_eq!(panel_nodes(HudState::default()), 0);
}

#[test]
fn the_panel_shows_the_chases_own_bounty_not_the_banked_total() {
    let original = PanelModel::of(&chase(PursuitPhase::Active), Detail::Original, true).expect("a chase");
    assert_eq!(original.bounty, Some(12500), "the chase's points, not the 40,000 of the bounty row");
    let mut outside = chase(PursuitPhase::Active);
    outside.context.chase_bounty = None;
    assert_eq!(PanelModel::of(&outside, Detail::Advanced, true).expect("a chase").bounty, None, "outside career mode");
}

#[test]
fn the_escape_card_says_the_bounty_earned_in_career_mode() {
    let escaped = end(EndReason::Evaded, 1.0);
    let earned = Bounty { earned: Some(12500), total: Some(52500) };
    assert_eq!(escape_line(&escaped, earned), "01:15   Cops wrecked: 2   +12,500 bounty   Total 52,500");
    assert_eq!(
        escape_line(&escaped, Bounty { earned: None, total: None }),
        "01:15   Cops wrecked: 2",
        "no bounty outside career mode"
    );
}

#[test]
fn the_meters_ticks_light_outward_and_the_last_one_partly() {
    assert_eq!([0, 6, 7, 13].map(|tick| lit(0.5, tick, 14)), [1.0, 1.0, 0.0, 0.0]);
    assert!((lit(0.25, 3, 14) - 0.5).abs() < 1e-5, "half of the fourth tick");
    assert_eq!([lit(0.0, 0, 14), lit(1.0, 13, 14)], [0.0, 1.0]);
}

/// What stands at the bottom centre in `phase` with these values of the chase.
fn gauge(phase: PursuitPhase, info: bool, change: impl Fn(&mut PursuitHud)) -> Option<Gauge> {
    let mut hud = chase(phase);
    change(hud.pursuit.as_mut().expect("a chase"));
    Gauge::of(&PanelModel::of(&hud, Detail::Original, info).expect("a chase"))
}

#[test]
fn the_meter_is_up_through_the_chase_and_goes_both_ways() {
    let fills = |busted: f32| match gauge(PursuitPhase::Active, true, |chase| chase.busted = busted) {
        Some(Gauge::Meter([bust, away])) => (bust.fill, away.fill),
        other => panic!("no meter at {busted}: {other:?}"),
    };
    assert_eq!(fills(0.0), (0.0, 0.0), "up with nothing to say");
    assert_eq!(fills(0.6), (0.6, 0.0));
    assert_eq!(fills(-0.7), (0.0, 0.7), "the police fall behind");
    assert!(matches!(gauge(PursuitPhase::Search, true, |_| ()), Some(Gauge::Meter(_))), "out of sight too");
}

#[test]
fn the_cooldown_has_its_own_bar_from_its_first_moment() {
    let bar = |info, evade| gauge(PursuitPhase::Cooldown, info, |chase| chase.evade = evade);
    assert_eq!(bar(true, 0.0), Some(Gauge::Cooldown { fill: 0.0, hiding: false }), "up while it is empty");
    assert_eq!(bar(false, 0.4), Some(Gauge::Cooldown { fill: 0.4, hiding: false }), "without the details as well");
    assert_eq!(gauge(PursuitPhase::Active, false, |chase| chase.busted = 0.5), None, "a detail");
    assert!(matches!(gauge(PursuitPhase::Active, true, |_| ()), Some(Gauge::Meter(_))), "seen again");
}

/// The words of the chase's layout after a second of each of `states`, one after another.
fn words_after(states: &[HudState]) -> Vec<String> {
    let cell = CustomFeedCell::new();
    let mut panel = PursuitPanel::new(cell.clone());
    let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
    for frame in 0..60 * states.len() {
        let (hud, now) = (Arc::new(states[frame / 60].clone()), frame as f32 / 60.0);
        cell.set(CustomFeed { hud, elapsed_s: now, delta_s: 1.0 / 60.0, ..CustomFeed::default() });
        panel.layout(&LayoutCx::new(&skin, now), Rect::SCREEN);
    }
    let mut out = DrawList::new();
    panel.build(&mut out);
    out.iter().filter_map(|node| node.text.clone()).map(|text| text.to_string()).collect()
}

#[test]
fn a_race_shows_nothing_of_the_chase_and_free_roam_and_a_pursuit_event_all_of_it() {
    let race = RaceHud { place: 2, racers: 4, lap: Some((1, 3)), clock: 12.0, progress: 0.2, count: None };
    let backup =
        |hud: HudState| HudState { pursuit: hud.pursuit.map(|chase| PursuitHud { backup_eta: 24.0, ..chase }), ..hud };
    for (phase, bar) in [
        (PursuitPhase::Active, "BUSTED"),
        (PursuitPhase::Active, "BACKUP IN"),
        (PursuitPhase::Search, "BUSTED"),
        (PursuitPhase::Cooldown, "COOLDOWN"),
    ] {
        let free = backup(chase(phase));
        let raced = HudState { race: Some(race), ..free.clone() };
        let event = HudState { pursuit_event: true, ..raced.clone() };
        let shown = |states: &[HudState]| words_after(states).iter().any(|word| word == bar);
        assert!(shown(std::slice::from_ref(&free)), "{phase:?} {bar} in free roam");
        assert!(shown(&[event]), "{phase:?} {bar} in a pursuit event");
        assert_eq!(words_after(std::slice::from_ref(&raced)), Vec::<String>::new(), "{phase:?} in a race");
        assert_eq!(words_after(&[free.clone(), raced.clone()]), Vec::<String>::new(), "a chase taken into a race");
        assert!(shown(&[raced, free]), "{phase:?} {bar} is back when the chase outlives the race");
    }
}

#[test]
fn the_hiding_mark_stands_on_the_cooldown_bar_alone() {
    let hidden = |phase, share| gauge(phase, true, |chase| chase.hiding = Some(share));
    assert_eq!(hidden(PursuitPhase::Cooldown, 0.3), Some(Gauge::Cooldown { fill: 0.4, hiding: true }));
    assert_eq!(hidden(PursuitPhase::Cooldown, 0.0), Some(Gauge::Cooldown { fill: 0.4, hiding: false }));
    assert!(matches!(hidden(PursuitPhase::Active, 0.3), Some(Gauge::Meter(_))));
}

#[test]
fn the_cooldown_bar_says_its_words() {
    let texts = |hiding: Option<f32>| {
        let cell = CustomFeedCell::new();
        let mut panel = PursuitPanel::new(cell.clone());
        let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
        let mut hud = chase(PursuitPhase::Cooldown);
        hud.pursuit = hud.pursuit.map(|chase| PursuitHud { hiding, evade: 0.0, ..chase });
        let hud = Arc::new(hud);
        for now in [1.0, 2.0] {
            let settings = HudSettings { pursuit_info: false, ..HudSettings::default() };
            cell.set(CustomFeed { hud: Arc::clone(&hud), settings, elapsed_s: now, ..CustomFeed::default() });
            panel.layout(&LayoutCx::new(&skin, now), Rect::SCREEN);
        }
        let mut out = DrawList::new();
        panel.build(&mut out);
        out.iter().filter_map(|node| node.text.clone()).map(|text| text.to_string()).collect::<Vec<_>>()
    };
    let count = |texts: &[String], word: &str| texts.iter().filter(|text| *text == word).count();
    let (open, hidden) = (texts(None), texts(Some(0.5)));
    assert_eq!((count(&open, "COOLDOWN"), count(&open, "HIDING")), (2, 0), "the panel's status and the bar: {open:?}");
    assert_eq!((count(&hidden, "COOLDOWN"), count(&hidden, "HIDING")), (2, 1), "{hidden:?}");
}

#[test]
fn the_cost_to_the_state_comes_up_when_it_rises_and_goes_again() {
    let cell = CustomFeedCell::new();
    let mut panel = PursuitPanel::new(cell.clone());
    let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
    let mut texts = |cost: u32, now: f32| -> String {
        let mut hud = chase(PursuitPhase::Active);
        hud.police_intel.cost_to_state = cost;
        let settings = HudSettings::default();
        cell.set(CustomFeed { hud: Arc::new(hud), settings, elapsed_s: now, ..CustomFeed::default() });
        panel.layout(&LayoutCx::new(&skin, now), Rect::SCREEN);
        let mut out = DrawList::new();
        panel.build(&mut out);
        out.iter().filter_map(|node| node.text.clone()).collect::<Vec<_>>().join("|")
    };
    assert!(!texts(1000, 1.0).contains("1,000"), "a chase that begins with a cost has not risen");
    assert!(!texts(1000, 2.0).contains("1,000"));
    assert!(texts(3500, 3.0).contains("3,500"), "a rise shows the total");
    assert!(!texts(3500, 9.0).contains("3,500"), "for a moment");
}

#[test]
fn the_milestones_say_what_is_done_what_rises_and_what_was_reached() {
    let cell = CustomFeedCell::new();
    let mut panel = PursuitPanel::new(cell.clone());
    let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
    let slot = |value: f32, goal: f32| {
        let display = MilestoneDisplay::Number;
        BoardSlot { icon: 1, label: None, display, value, goal, done: value >= goal }
    };
    let mut texts = |wrecked: f32, now: f32, info: bool| -> Vec<String> {
        let mut hud = chase(PursuitPhase::Active);
        hud.milestone_board = Some(MilestoneBoard { slots: vec![slot(7.0, 90.0), slot(wrecked, 8.0), slot(5.0, 5.0)] });
        let settings = HudSettings { pursuit_info: info, ..HudSettings::default() };
        cell.set(CustomFeed { hud: Arc::new(hud), settings, elapsed_s: now, ..CustomFeed::default() });
        panel.layout(&LayoutCx::new(&skin, now), Rect::SCREEN);
        let mut out = DrawList::new();
        panel.build(&mut out);
        out.iter().filter_map(|node| node.text.clone()).map(|text| text.to_string()).collect()
    };
    let has = |texts: &[String], wanted: &str| texts.iter().any(|text| text == wanted);
    texts(6.0, 0.0, true);
    let first = texts(6.0, 1.0, true);
    assert!(has(&first, "1/3") && has(&first, "DONE") && has(&first, "/90"), "{first:?}");
    let risen = texts(7.0, 2.0, true);
    assert!(has(&risen, "/8") && !has(&risen, "/90"), "the one that rose is there at once: {risen:?}");
    let reached = texts(8.0, 3.0, true);
    assert!(has(&reached, "2/3") && has(&reached, "REACHED"), "{reached:?}");
    let later = texts(8.0, 6.5, true);
    assert!(has(&later, "/90") && !has(&later, "REACHED"), "{later:?}");
    assert!(!has(&texts(8.0, 7.0, false), "2/3"), "off with the panel's details");
}

#[test]
fn the_score_switch_takes_the_cost_to_the_state_away() {
    let cost = |score_hidden| {
        let hud = HudState { score_hidden, ..chase(PursuitPhase::Active) };
        PanelModel::of(&hud, Detail::Advanced, true).expect("a chase").cost_to_state
    };
    assert_eq!((cost(false), cost(true)), (Some(25000), None));
}
