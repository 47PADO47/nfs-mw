//! Tests for the backup's tag: the countdown, its last seconds, an arrival against a call-off, and where it stands.

use std::sync::Arc;

use blackbox_ui::{Component, DrawList, LayoutCx, Rect, UiNode};

use super::{ARRIVED_SECS, Backup, Says, time};
use crate::hud::PursuitPhase::{self, Active, Cooldown, Search};
use crate::hud::{HudState, PursuitHud};
use crate::settings::hud::HudSettings;
use crate::ui::theme::custom::feed::{CustomFeed, CustomFeedCell};
use crate::ui::theme::custom::pursuit::PursuitPanel;
use crate::ui::theme::custom::tokens::{CustomLook, Motion, skin};

fn chase(phase: PursuitPhase, backup_eta: f32) -> HudState {
    let cooldown = phase == PursuitPhase::Cooldown;
    HudState {
        pursuit_phase: phase,
        pursuit: Some(PursuitHud { secs: 90.0, backup_eta, cooldown, ..PursuitHud::default() }),
        ..HudState::default()
    }
}

/// What the tag says at the end of `frames`, each the time, the phase and the seconds left.
fn says(frames: &[(f32, PursuitPhase, f32)]) -> Option<Says> {
    let mut backup = Backup::default();
    frames.iter().for_each(|&(now, phase, eta)| backup.update(&chase(phase, eta), now));
    backup.tag(frames.last()?.0, &Motion::FULL).map(|tag| tag.says)
}

/// The words the chase's panel draws for `frames`, and where they are, after the last one.
fn drawn(frames: &[(f32, PursuitPhase, f32)], settings: HudSettings) -> Vec<(String, f32, f32)> {
    let cell = CustomFeedCell::new();
    let mut panel = PursuitPanel::new(cell.clone());
    let skin = skin(CustomLook::default(), [255, 200, 80, 255]);
    for &(now, phase, eta) in frames {
        cell.set(CustomFeed { hud: Arc::new(chase(phase, eta)), settings, elapsed_s: now, ..CustomFeed::default() });
        panel.layout(&LayoutCx::new(&skin, now), Rect::SCREEN);
    }
    let mut out = DrawList::new();
    panel.build(&mut out);
    let text = |node: &UiNode| {
        let at = node.world.w_axis;
        node.text.as_ref().map(|text| (text.to_string(), at.x, at.y))
    };
    out.iter().filter_map(text).collect()
}

#[test]
fn the_time_reads_as_a_countdown_and_in_tenths_at_the_end() {
    let said = [120.0, 23.2, 10.01, 10.0, 9.47, 0.04, -1.0].map(time);
    assert_eq!(said, ["2:00", "0:24", "0:11", "10.0", "9.4", "0.0", "0.0"]);
}

#[test]
fn a_countdown_that_runs_out_has_arrived_and_the_word_goes_again() {
    let frames = [(0.0, Active, 0.1), (0.1, Active, 0.0)];
    assert_eq!(says(&frames), Some(Says::Arrived));
    let later = |now| says(&[frames[0], frames[1], (now, Active, 0.0)]);
    assert_eq!(later(ARRIVED_SECS), Some(Says::Arrived));
    assert_eq!(later(ARRIVED_SECS + 0.3), None);
}

#[test]
fn a_backup_called_off_does_not_arrive() {
    assert_eq!(says(&[(0.0, Cooldown, 24.0)]), None, "none in the cooldown");
    let off = [(0.0, Search, 24.0), (0.1, Cooldown, 0.0)];
    assert_eq!(says(&off), Some(Says::On(24.0)), "it leaves as it stood");
    assert_eq!(says(&[off[0], off[1], (0.4, Cooldown, 0.0)]), None);
    assert_eq!(says(&[(0.0, Active, 0.2), (0.1, Cooldown, 0.0), (0.4, Cooldown, 0.0)]), None, "nor in the last moment");
    assert_eq!(says(&[(0.0, Active, 5.0), (1.0, PursuitPhase::None, 0.0), (1.5, Active, 0.0)]), None);
}

#[test]
fn the_next_call_waits_for_the_last_ones_arrival() {
    let frames = [(0.0, Active, 0.1), (0.1, Active, 90.0)];
    assert_eq!(says(&frames), Some(Says::Arrived));
    assert_eq!(says(&[frames[0], frames[1], (3.0, Active, 87.0)]), Some(Says::On(87.0)));
}

#[test]
fn the_tag_comes_up_once_and_holds_while_the_countdown_does() {
    let mut backup = Backup::default();
    let mut at = |now: f32, eta: f32| {
        backup.update(&chase(Active, eta), now);
        backup.tag(now, &Motion::FULL).expect("a tag")
    };
    let first = at(5.0, 60.0);
    assert_eq!((first.up, first.shown), (0.0, 0.0));
    let up = at(5.5, 59.5);
    assert_eq!((up.up, up.shown, up.age), (1.0, 1.0, 0.5));
    assert_eq!(at(7.0, 59.5).up, 1.0, "out of sight the time stands still");
    assert_eq!(at(7.5, 9.9).age, 0.0, "the last seconds change its look");
}

#[test]
fn the_backup_is_on_screen_once_at_the_bottom_centre_clear_of_the_meter() {
    let texts = drawn(&[(0.0, Active, 24.5), (1.0, Active, 23.5)], HudSettings::default());
    let found =
        |word: &str| texts.iter().filter(|(text, ..)| text == word).map(|&(_, x, y)| (x, y)).collect::<Vec<_>>();
    let (label, time, busted) = (found("BACKUP IN"), found("0:24"), found("BUSTED"));
    assert_eq!((label.len(), time.len(), busted.len()), (1, 1, 1), "{texts:?}");
    assert!(label[0].0 < 0.0 && time[0].0 > 0.0, "about the middle: {label:?} {time:?}");
    assert!((label[0].1 - time[0].1).abs() < 0.01, "side by side");
    let above = busted[0].1 - label[0].1;
    assert!((15.0..40.0).contains(&above), "right above the meter: {above}");
}

#[test]
fn the_backup_goes_with_the_chases_details() {
    let bare = HudSettings { pursuit_info: false, ..HudSettings::default() };
    let texts = drawn(&[(0.0, Active, 24.5), (1.0, Active, 23.5)], bare);
    assert!(texts.iter().all(|(text, ..)| text != "BACKUP IN"), "{texts:?}");
}
