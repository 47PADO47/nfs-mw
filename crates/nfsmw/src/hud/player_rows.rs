//! The original's HUD switches of the Player page (`docs/specs/player-options.md`), applied to the state the scene
//! filled: the parts the player hid, and the Split Time line.

use bevy_ecs::prelude::*;
use bevy_time::Time;
use blackbox_ui::{ThemeId, UiTree};

use super::race::{Count, Message, MessageKind};
use super::split_time::{Moment, Split, SplitTimer};
use super::state::HudState;
use crate::settings::player_rows::{PlayerRows, SplitTime};
use crate::settings::{Settings, UiStyle};
use crate::ui::theme::custom::mode::Detail;
use crate::ui::theme::custom::race::strip::StripModel;
use crate::ui::theme::{ElementId, UiThemes, hud_layer_without};

/// The line's caption (`SPLIT TIME`).
const LABEL_SPLIT_TIME: u32 = 0x7771_A159;
/// The seconds the line stays up: the length of its script.
const LINE_SECS: f32 = 3.2;

/// The Split Time line between frames.
#[derive(Default)]
pub(super) struct Splits {
    timer: SplitTimer,
    /// A gap that waits for another line to leave.
    waiting: Option<Split>,
    line: Option<(Message, f32)>,
    serial: u32,
}

/// Applies the player's switches to this frame's state. Runs after the scene's state is taken over.
pub(super) fn apply(settings: Res<Settings>, time: Res<Time>, mut state: ResMut<HudState>, mut splits: Local<Splits>) {
    if state.trial.is_some() && settings.hud_options.palette != crate::settings::hud::HudPalette::Default {
        describe_gap(&mut state);
    }
    let mut rows = settings.player_rows;
    if gap_is_on_strip(&settings, &state) {
        rows.split_time = SplitTime::Off;
    }
    splits.apply(&mut state, rows, time.delta_secs());
}

/// Keep the sign and add a word when the player chose an accessible palette.
fn describe_gap(state: &mut HudState) {
    let Some(Message { kind: MessageKind::Split { ahead }, text, .. }) = &mut state.message else { return };
    let Some((caption, value)) = text.split_once('\n') else { return };
    let line = match *ahead {
        true => crate::i18n::t!("hud-trial-ahead", value = value),
        false => crate::i18n::t!("hud-trial-behind", value = value),
    };
    *text = format!("{caption}\n{line}");
}

/// Whether the Custom race strip shows the gap to the rival all the time (`docs/specs/custom-hud/race.md`): the Split Time
/// line would say the same in the middle of the screen. Without the strip or its gap the line stays.
fn gap_is_on_strip(settings: &Settings, state: &HudState) -> bool {
    let strip = settings.ui_style == UiStyle::Custom && settings.hud_options.race_info;
    strip
        && settings.player_rows.race_information
        && StripModel::of(state, Detail::of(&settings.hud_options)).is_some_and(|strip| strip.rival.is_some())
}

fn hide(state: &mut HudState, rows: PlayerRows) {
    state.gauges_hidden = !rows.gauges;
    state.race_info_hidden = !rows.race_information;
    state.score_hidden = !rows.score;
    if !rows.score {
        state.context.race_points = None;
    }
    if !rows.leaderboard {
        state.leaders = None;
    }
}

impl Splits {
    /// Puts up this player's Split Time line and hides the parts the switches turn off.
    pub(super) fn apply(&mut self, state: &mut HudState, rows: PlayerRows, dt: f32) {
        self.advance(state, rows.split_time, dt);
        hide(state, rows);
    }

    fn advance(&mut self, state: &mut HudState, option: SplitTime, dt: f32) {
        let before_start =
            state.race.is_none_or(|race| matches!(race.count, Some(Count::Three | Count::Two | Count::One)));
        // The race clock owns a trial's split, including its lifetime through pause.
        if state.trial.is_some() {
            return;
        }
        if before_start {
            *self = Self { serial: self.serial, ..Self::default() };
            return;
        }
        if let Some(split) = moment(state, |now| self.timer.step(now)) {
            self.waiting = Some(split);
        }
        if option == SplitTime::Off {
            self.waiting = None;
            self.line = None;
            return;
        }
        // Another line of the group takes the place of this one; a new gap waits until it is gone.
        if state.message.as_ref().is_some_and(|m| !matches!(m.kind, MessageKind::Split { .. })) {
            self.line = None;
            return;
        }
        if let Some(split) = self.waiting.take() {
            self.serial += 1;
            let text = split.text(&super::game_word(LABEL_SPLIT_TIME, "SPLIT TIME"));
            let kind = MessageKind::Split { ahead: split.ahead };
            self.line = Some((Message::of(self.serial, text, kind), LINE_SECS));
        }
        self.line = self.line.take().map(|(line, left)| (line, left - dt)).filter(|(_, left)| *left > 0.0);
        state.message = self.line.as_ref().map(|(line, _)| line.clone());
    }
}

/// Hands the race of `state` to `step`; `None` without a leaderboard that holds the player.
fn moment(state: &HudState, step: impl FnOnce(Moment) -> Option<Split>) -> Option<Split> {
    let (race, info, leaders) = (state.race?, state.race_info.as_ref()?, state.leaders.as_ref()?);
    let percent: Vec<f32> = leaders.rows.iter().map(|row| row.percent).collect();
    step(Moment {
        kind: info.kind,
        laps: race.lap.map_or(1, |(_, laps)| laps),
        clock: race.clock,
        percent: &percent,
        player: leaders.player?,
    })
}

/// The HUD layer of a theme that composes its own, without the slots the player hid.
pub(super) fn layer(themes: &UiThemes, state: &HudState, time_s: f32) -> UiTree {
    // The Custom gauge is one piece in the speedometer's slot, and leaves out what the player hid itself.
    let whole_gauge = themes.provided_by(ElementId::Speedometer) == Some(ThemeId::Custom);
    hud_layer_without(themes, time_s, |slot| match slot == ElementId::Speedometer && whole_gauge {
        true => state.gauges_hidden && state.speedometer_hidden(),
        false => hides(state, slot),
    })
}

fn hides(state: &HudState, slot: ElementId) -> bool {
    match slot {
        ElementId::Tachometer
        | ElementId::GearIndicator
        | ElementId::Nitrous
        | ElementId::Turbo
        | ElementId::DragInstruments
        | ElementId::Speedbreaker => state.gauges_hidden,
        ElementId::Speedometer => state.speedometer_hidden(),
        ElementId::RaceStatus => state.race_info_hidden,
        _ => false,
    }
}

#[cfg(test)]
#[path = "player_rows_tests.rs"]
mod tests;
