//! Race details shown after Interact at a career marker. See docs/specs/career-engage-event.md.
use bevy_ecs::prelude::{Local, Res, ResMut};
use blackbox_feng::ObjectRef;
use blackbox_feng::ids::PAD_BACK;

use super::race::{self, RacePage, RaceRow, game_text};
use super::{MAP, Maps};
use crate::frontend::custom_race::records;
use crate::frontend::logic::{Command, Cx, Footer, ListScreen, Pick, ScreenLogic};
use crate::frontend::quick_play::text;
use crate::input::{Action, ActionState};
use crate::settings::SpeedUnits;
use crate::ui::UiAssets;
use crate::ui::theme::MenuList;

pub(crate) const PACKAGE: &str = "EngageEventDialog.fng";
const ACCEPT: u32 = 0xD72F_002A;
const DECLINE: u32 = 0x694B_896E;
const TRACK: u32 = 0xF601_F2D4;
const MODE: u32 = 0xA01B_9361;
const ICON: u32 = 0xAD9E_232A;
const LAPS: u32 = 0x644A_B208;
const DISTANCE: u32 = 0xBCE1_3923;
const POLICE: u32 = 0x762F_1D7A;
const BEST: u32 = 0x8FD4_1BB4;
const AVERAGE: u32 = 0x35D1_AB83;
const TOP: u32 = 0xDE91_45FB;
const CASH: u32 = 0x4527_6F1F;

/// Run before frontend commands can close the page. The world updates later in the same frame.
/// The pad's South and East buttons also drive the handbrake and nitrous, respectively.
pub(crate) fn guard_input(
    frontend: Res<crate::frontend::Frontend>,
    mut actions: ResMut<ActionState>,
    mut held: Local<[bool; 3]>,
) {
    let showing = frontend.screens.top().is_some_and(|name| name.eq_ignore_ascii_case(PACKAGE));
    guard_buttons(showing, &mut actions, &mut held);
}

fn guard_buttons(showing: bool, input: &mut ActionState, held: &mut [bool; 3]) {
    for (blocked, action) in held.iter_mut().zip([Action::Interact, Action::Handbrake, Action::Nos]) {
        *blocked = (showing || *blocked) && input.pressed(action);
        if *blocked {
            input.consume(action);
        }
    }
}

pub(crate) struct Dialog {
    row: RaceRow,
    zone: Option<String>,
    maps: Maps,
    /// The page for a look that draws it itself, `None` where the package is drawn.
    page: Option<page::Preview>,
}

impl Dialog {
    /// If either the screen or the row is missing, keep the exact zone for normal direct entry.
    pub(crate) fn read(bin: u8, event: &str, zone: String, installed: bool) -> Result<Box<Self>, String> {
        let Some(row) = installed.then(|| RacePage::event(bin, event)).flatten() else { return Err(zone) };
        Ok(Box::new(Self { row, zone: Some(zone), maps: Maps::default(), page: None }))
    }

    /// The button of an answer.
    fn button(cx: &Cx, accept: bool) -> Option<ObjectRef> {
        cx.object(if accept { ACCEPT } else { DECLINE })
    }

    /// Keeps the selected answer of the page the one the package has the focus on.
    fn follow(&mut self, cx: &mut Cx) {
        let accept = Self::button(cx, true).is_some_and(|button| cx.rt.current_button(cx.package) == Some(button));
        if let Some(page) = self.page.as_mut() {
            page.accept = accept;
        }
    }

    fn finish(&mut self, cx: &mut Cx, accept: bool) {
        let Some(zone) = self.zone.take() else { return };
        self.maps.release(cx.assets);
        cx.send(match accept {
            true => Command::AcceptRaceMarker { zone },
            false => Command::Resume,
        });
    }
}

impl ScreenLogic for Dialog {
    fn start(&mut self, cx: &mut Cx) {
        let row = &self.row;
        let metric = cx.settings.speed_units == SpeedUnits::Metric;
        let length_unit = game_text(text::unit_label(metric));
        let speed_unit = game_text(if metric { race::KPH_LABEL } else { race::MPH_LABEL });
        let speed = |value: Option<f32>| {
            let kmh = value.unwrap_or_default();
            let shown = if metric { kmh } else { kmh * race::KMH_TO_MPH };
            format!("{shown:.0} {speed_unit}")
        };
        cx.text_object(TRACK, &race::track_name(&row.event));
        cx.text_object(MODE, &game_text(text::mode_label(row.kind)));
        if let Some(icon) = cx.object(ICON) {
            cx.rt.set_texture(icon, text::mode_icon(row.kind));
        }
        cx.text_object(LAPS, &row.laps.to_string());
        cx.text_object(DISTANCE, &text::length_text(row.length, metric, &length_unit));
        cx.text_object(POLICE, &race::police_text(row));
        cx.text_object(BEST, &records::time_text(row.time()));
        cx.text_object(AVERAGE, &speed(row.score.average_speed_kmh()));
        cx.text_object(TOP, &speed(row.score.top_speed_kmh()));
        cx.text_object(CASH, &crate::i18n::fmt::grouped(i64::from(row.cash)));
        cx.hide(MAP, true);
        self.maps.start(vec![row.map]);
        if let Some(button) = cx.object(DECLINE) {
            cx.rt.focus_button(button);
        }
        if cx.screen_list_look(ListScreen::RoadEvent) {
            self.page = Some(page::Preview::of(&self.row, metric, cx));
        }
        self.follow(cx);
    }

    fn tick(&mut self, cx: &mut Cx, _dt: f32) {
        self.maps.poll(cx.assets);
        if let Some(map) = cx.object(MAP)
            && cx.assets.texture(self.row.map).is_some()
        {
            cx.rt.set_texture(map, self.row.map);
            cx.rt.set_uv(map, self.row.crop.uv());
            cx.rt.set_hidden(map, false);
        }
        self.follow(cx);
    }

    fn vertical(&self) -> bool {
        self.page.is_some()
    }

    fn footer(&self) -> Footer {
        match self.page {
            Some(_) => Footer::BackAccept,
            None => Footer::Standard,
        }
    }

    fn list(&self, assets: &UiAssets) -> Option<MenuList> {
        self.page.as_ref().map(|page| page.list(&self.row, assets))
    }

    fn pick_row(&mut self, cx: &mut Cx, row: usize, pick: Pick) {
        let accept = row == 0;
        if let Some(button) = Self::button(cx, accept) {
            cx.rt.focus_button(button);
        }
        self.follow(cx);
        if matches!(pick, Pick::Press(..)) {
            cx.press_sound(|cx| self.finish(cx, accept));
        }
    }

    fn pressed(&mut self, cx: &mut Cx, button: u32) {
        let Some(object) = cx.guid(button) else { return };
        if cx.object(ACCEPT) == Some(object) {
            self.finish(cx, true);
        }
        if cx.object(DECLINE) == Some(object) {
            self.finish(cx, false);
        }
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        if message == PAD_BACK {
            self.finish(cx, false);
        }
    }
}

#[path = "engage_page.rs"]
mod page;

#[cfg(test)]
#[path = "engage_tests.rs"]
mod tests;
