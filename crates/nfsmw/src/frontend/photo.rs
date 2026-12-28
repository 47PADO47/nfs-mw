//! The win photo (`InGamePhotoMaster.fng`): the screen after a race win (the Lua graph's `ShowWinningPostRaceScreen`), and
//! the photo of a speed trap in free roam. One group of the package is shown by the kind of result: `SPRINT_GROUP`,
//! `RIVAL_GROUP` (career bosses), `TOLL_BOOTH_GROUP` or `SPEEDTRAP_GROUP`. The frozen world behind it is the
//! photo. After a race win the buttons are Race Stats (the standings page of `post_race/`), Restart (which asks OK or
//! Cancel first) and Continue; after a trap only Continue. A look with a page of its own (`photo_page.rs`) gets the same
//! figures as a list, once the photo is taken. `docs/provenance/race-mode.md` section 10 has what is known of the package.

use blackbox_feng::fe_hash_upper;
use blackbox_feng::ids::{PAD_ACCEPT, PAD_BUTTON0};
use blackbox_feng::runtime::pad;

use super::confirm::Confirm;
use super::logic::{Command, Cx, ListScreen, ScreenLogic};
use crate::i18n::{self, fmt::grouped, t};
use crate::settings::SpeedUnits;
use crate::ui::UiAssets;
use crate::ui::theme::MenuList;
use crate::viewer::{PhotoKind, PhotoMoment, PhotoReport, RaceAnswer, RaceReport};

/// The groups and their APPEAR script; the separate fade-out ends hidden.
const SPRINT_GROUP: u32 = 0xE057_94EB;
const RIVAL_GROUP: u32 = 0x895E_5289;
const TOLL_BOOTH_GROUP: u32 = 0xC591_84C1;
const SPEEDTRAP_GROUP: u32 = 0xFBE6_5EB3;
const APPEAR: u32 = 0x5079_C8F8;
/// The package's event handler string (`EVENT HANDLER`) and its entrance script (500 ms: `0xBDFD2DF9` to the parts,
/// `INIT_COMPLETE`, and the message that switches the buttons on).
const EVENT_HANDLER: u32 = 0x47FF_4E7C;
const ENTRANCE: u32 = 0x0013_C37B;
/// The speed trap's camera frame (`ROCKPORT POLICE VID CAM 01`), shown with its group.
const CAMERA_FRAME: u32 = 0x857F_B472;
/// The picture of the photo (`photofinish_toobooth.tga` as shipped): a polaroid on gravel whose window is transparent, so
/// the world behind it, seen from the finish camera, is the photo. The race names the texture it is swapped for.
const PICTURE: u32 = 0x286A_9CD4;
/// The strings: the cash line and the time line of the sprint, rival and tollbooth groups, and the speed trap's.
const SPRINT_CASH: u32 = 0x3D17_73DD;
const SPRINT_TIME: u32 = 0xAB6A_AFDD;
const RIVAL_CASH: u32 = 0x9F4D_F5BB;
const RIVAL_TIME: u32 = 0x37BE_A03B;
const TOLL_SPEED: u32 = 0x8BB3_9726;
const TOLL_TIME: u32 = 0x424B_B244;
const TOLL_CASH: u32 = 0x4242_3E94;
const TOLL_BONUS: u32 = 0x8A7F_929C;
const TRAP_SPEED: u32 = 0xFCBE_3F57;
/// The language labels of the cash word (`PHOTOFINISH_CASH`), the bounty line (`RAP_TOTAL_BOUNTY`, a `%$d` template) and
/// the speed units (`HUD_KMH`, `HUD_MPH`).
const CASH_WORD: u32 = 0xB7F2_B3C8;
const BOUNTY_TEMPLATE: u32 = 0x364E_4525;
const KPH_LABEL: u32 = 0x8569_A25F;
const MPH_LABEL: u32 = 0x8569_AB44;
const TRAP_BOUNTY: u32 = 0x3233_F0A4;
/// The messages of the footer buttons: Race Stats and Restart (`PAD_BUTTON4` and `PAD_BUTTON5`).
const STATS: u32 = PAD_BUTTON0 + 4;
const RESTART: u32 = PAD_BUTTON0 + 5;
/// The same buttons as pad bits: the second button (key 2) and key 1.
const STATS_BIT: u32 = pad::BUTTON0 << 4;
const RESTART_BITS: u32 = (pad::BUTTON0 << 1) | (pad::BUTTON0 << 5);
/// The native screen's two camera intervals, followed by its 500 ms input entrance.
const ENTRANCE_AT: f32 = 1.5;
const INPUT_AT: f32 = ENTRANCE_AT + 0.5;
/// How long a page of the look's own waits for the shutter's sound before it does without, seconds.
const NO_SOUND: f32 = 0.1;

#[path = "photo_page.rs"]
mod page;

/// Shows a [`PhotoReport`], with the race's report behind its Race Stats button.
pub struct PhotoLogic {
    photo: PhotoReport,
    report: Option<RaceReport>,
    /// The group has been faded in: the package's own first script rests it hidden, so the fade starts after the first
    /// frame.
    faded: bool,
    elapsed: f32,
    /// When the shutter's sound was asked for.
    shutter: Option<f32>,
    /// The picture is swapped for the race's backdrop and shown (the install has the texture).
    picture: bool,
    /// The buttons that already acted in this frame, as pad bits: a press reaches the screen as a pad bit and as the package's
    /// message, and must act once.
    done: u32,
    /// The look in use draws the page from its list, and the unit it says speeds in.
    listed: bool,
    units: SpeedUnits,
}

impl PhotoLogic {
    /// The photo of a won race, with the lap table behind Race Stats.
    pub fn for_race(photo: PhotoReport, report: RaceReport) -> Self {
        Self { report: Some(report), ..Self::for_trap(photo) }
    }

    /// The photo of a speed trap: Continue only.
    pub fn for_trap(photo: PhotoReport) -> Self {
        Self {
            photo,
            report: None,
            faded: false,
            elapsed: 0.0,
            shutter: None,
            picture: false,
            done: 0,
            listed: false,
            units: SpeedUnits::default(),
        }
    }

    /// Race Stats: the results, over the photo (their Back returns to it). Once per press.
    fn show_stats(&mut self, cx: &mut Cx) {
        let Some(report) = self.report.clone() else { return };
        if self.once(STATS_BIT) {
            cx.send(Command::ShowResults(report));
        }
    }

    /// Restart: the in-race question. Once per press.
    fn ask_restart(&mut self, cx: &mut Cx) {
        if self.report.is_some() && self.once(RESTART_BITS) {
            cx.send(Command::Confirm(Confirm::restart_results()));
        }
    }

    /// Whether the button `bit` has not acted yet in this frame; the first ask takes it (`done`).
    fn once(&mut self, bit: u32) -> bool {
        let first = self.done & bit == 0;
        self.done |= bit;
        first
    }

    /// Whether the photo is taken now. The package shows its print as it asks for the shutter's sound, as the original does. A
    /// page of the look's own flashes, so it waits until the sound plays, a frame later as a rule.
    fn shutter_went(&mut self) -> bool {
        if self.elapsed < ENTRANCE_AT {
            return false;
        }
        let Some(asked) = self.shutter else {
            self.shutter = Some(self.elapsed);
            crate::audio::menu::request_photo_finish();
            return !self.listed;
        };
        crate::audio::menu::photo_finish_answered() || self.elapsed - asked >= NO_SOUND
    }

    /// Tells the world, whose picture settles from the flash. Only for a page of the look's own.
    fn light_the_picture(&self, cx: &mut Cx) {
        if self.listed {
            let calm = cx.settings.enhanced_weather.reduced_flashes;
            cx.send(Command::PhotoMoment(PhotoMoment::Taken { won: self.report.is_some(), calm }));
        }
    }

    fn take_look(&mut self, cx: &Cx) {
        self.listed = cx.screen_list_look(ListScreen::Photo);
        self.units = cx.settings.speed_units;
    }

    fn group(&self) -> u32 {
        if self.photo.kind == PhotoKind::SpeedTrap {
            return SPEEDTRAP_GROUP;
        }
        // The rival frame and the drag frame slope in opposite directions.
        match self.photo.picture.or_else(|| self.photo.kind.default_picture()) {
            Some("PHOTOFINISH_RIVAL") => RIVAL_GROUP,
            Some("PHOTOFINISH_TOOBOOTH") => TOLL_BOOTH_GROUP,
            _ => SPRINT_GROUP,
        }
    }

    fn fill(&self, cx: &mut Cx) {
        let p = &self.photo;
        let units = cx.settings.speed_units;
        let (cash, time) = match self.group() {
            SPEEDTRAP_GROUP => {
                cx.text_object(TRAP_SPEED, &speed_number(p.speed, units));
                let bounty = grouped(i64::from(p.bounty));
                let line = blackbox_text::printf::fill(&i18n::game_or_error(BOUNTY_TEMPLATE), &[bounty.as_str()]);
                cx.text_object(TRAP_BOUNTY, &line);
                return;
            }
            TOLL_BOOTH_GROUP => {
                cx.text_object(TOLL_SPEED, &speed(p.speed, units));
                cx.text_object(TOLL_BONUS, &format!("+{}", race_clock(p.time_left)));
                (TOLL_CASH, TOLL_TIME)
            }
            RIVAL_GROUP => (RIVAL_CASH, RIVAL_TIME),
            _ => (SPRINT_CASH, SPRINT_TIME),
        };
        if let Some((title, gap)) = p.kind.trial_summary() {
            cx.text_object(0xECAC_25A7, &title.to_uppercase());
            let mut line = super::custom_race::records::time_text(Some(p.time));
            if let Some(gap) = gap {
                line.push_str("   ");
                line.push_str(&gap);
            }
            cx.text_object(time, &line);
            return;
        }
        let value = speed(p.speed, units);
        let line = match p.kind {
            PhotoKind::SpeedTotal => format!("{}: {value}", i18n::game_or_error(0x7F54_569D)),
            _ => t!("results-photo-time-and-speed", time = race_clock(p.time), speed = value),
        };
        cx.text_object(time, &line);
        if p.cash > 0 {
            cx.text_object(cash, &format!("{}: {}", i18n::game_or_error(CASH_WORD), grouped(i64::from(p.cash))));
        } else {
            cx.text_object(cash, "");
        }
    }

    fn appear(&self, cx: &mut Cx) {
        for hash in [self.group(), PICTURE] {
            if let Some(object) = cx.object(hash) {
                cx.rt.set_alpha(object, 255);
                cx.rt.run_script(object, APPEAR);
            }
        }
        if self.photo.kind == PhotoKind::SpeedTrap
            && let Some(frame) = cx.object(CAMERA_FRAME)
        {
            cx.rt.run_script(frame, APPEAR);
        }
    }

    /// Swaps the package's picture for the race's backdrop (a polaroid with a transparent window, from
    /// `HUDTEXTURESPHOTOFINISH.BIN`, which the UI assets hold). Without the texture the picture stays hidden and the
    /// frozen world is shown whole.
    fn set_picture(&mut self, cx: &mut Cx) {
        let Some(name) = self.photo.picture else { return };
        let Some(picture) = cx.object(PICTURE) else { return };
        let key = fe_hash_upper(name);
        if cx.assets.texture(key).is_none() {
            log::warn!("photo: the backdrop {name} is not in the UI assets");
            return;
        }
        cx.rt.set_texture(picture, key);
        self.picture = true;
    }

    /// Keeps every other group of the package hidden, and the picture hidden unless it holds the race's backdrop.
    fn hold(&self, cx: &mut Cx) {
        let shown = self.group();
        for group in [SPRINT_GROUP, RIVAL_GROUP, TOLL_BOOTH_GROUP, SPEEDTRAP_GROUP] {
            cx.hide(group, group != shown);
        }
        // The entrance scripts can reveal their example prize again after start.
        if self.photo.cash == 0 {
            for label in [SPRINT_CASH, RIVAL_CASH, TOLL_CASH] {
                cx.hide(label, true);
            }
        }
        cx.hide(CAMERA_FRAME, self.photo.kind != PhotoKind::SpeedTrap);
        cx.hide(PICTURE, !self.picture);
        // These zero-length group APPEAR scripts leave their host alpha at zero.
        // The selected group is a static parent; its children's authored fades still run.
        if self.faded
            && let Some(group) = cx.object(shown)
        {
            cx.rt.set_alpha(group, 255);
        }
    }
}

/// The clock omits minutes on a sub-minute run. The PC timer truncates to hundredths.
fn race_clock(secs: f32) -> String {
    let ticks = (secs.max(0.0) * 100.0) as u64;
    let seconds = (ticks / 100) % 60;
    let fraction = ticks % 100;
    match ticks / 6000 {
        0 => format!("{seconds}.{fraction:02}"),
        minutes => format!("{minutes:2}:{seconds:02}.{fraction:02}"),
    }
}

/// A speed in the player's unit, with the unit's word.
fn speed(mps: f32, units: SpeedUnits) -> String {
    let unit = match units {
        SpeedUnits::Metric => KPH_LABEL,
        SpeedUnits::Imperial => MPH_LABEL,
    };
    format!("{} {}", speed_number(mps, units), i18n::game_or_error(unit))
}

/// The number of a speed in the player's unit, whole.
fn speed_number(mps: f32, units: SpeedUnits) -> String {
    match units {
        SpeedUnits::Metric => format!("{:.0}", mps * 3.6),
        SpeedUnits::Imperial => format!("{:.0}", mps * 2.236_936),
    }
}

impl ScreenLogic for PhotoLogic {
    fn holds_photo_audio_pause(&self) -> bool {
        self.faded
    }

    fn accepts_input(&self) -> bool {
        self.elapsed >= INPUT_AT
    }
    fn footer(&self) -> super::logic::Footer {
        super::logic::Footer::RacePhoto { race: self.report.is_some() }
    }

    /// The page is a list only once the photo is taken: until then the world is still seen through its cameras.
    fn vertical(&self) -> bool {
        self.listed && self.faded
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        self.vertical().then(|| self.page())
    }

    fn start(&mut self, cx: &mut Cx) {
        self.take_look(cx);
        crate::audio::menu::request_photo_transition();
        self.fill(cx);
        self.set_picture(cx);
        self.hold(cx);
    }

    fn tick(&mut self, cx: &mut Cx, dt: f32) {
        self.done = 0;
        self.take_look(cx);
        if dt.is_finite() && dt > 0.0 {
            self.elapsed += dt;
        }
        self.hold(cx);
        if !self.faded && self.shutter_went() {
            self.faded = true;
            // The package's entrance script, on its event handler: it sends the message the footer and the backing fade in
            // on, the end of the entrance and the one that switches the buttons on.
            if let Some(handler) = cx.object(EVENT_HANDLER) {
                cx.rt.run_script(handler, ENTRANCE);
            }
            self.appear(cx);
            self.light_the_picture(cx);
        }
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        match (message, self.report.is_some()) {
            // The footer keeps its first script: the original plays no other on it (read live on the win photo).
            (PAD_ACCEPT, true) => cx.send(Command::RaceAnswer(RaceAnswer::Exit)),
            (PAD_ACCEPT, false) if self.once(pad::ACCEPT) => cx.send(Command::AcceptTrapPhoto),
            (STATS, true) => self.show_stats(cx),
            (RESTART, true) => self.ask_restart(cx),
            _ => {}
        }
    }

    /// The footer's Race Stats and Restart buttons answer pad button 4 (key 2) and button 5 (key 1) whichever footer button
    /// has the focus, as the results screen's do and as the original's keys are (2 opens the results, 1 the Restart
    /// question, read live); the package's own message for the same press is passed over.
    fn pad_pressed(&mut self, cx: &mut Cx, bits: u32) {
        if self.report.is_none() && bits & pad::ACCEPT != 0 && self.once(pad::ACCEPT) {
            cx.send(Command::AcceptTrapPhoto);
        }
        if bits & STATS_BIT != 0 {
            self.show_stats(cx);
        }
        if bits & RESTART_BITS != 0 {
            self.ask_restart(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_drag_times_keep_the_hundredths_and_have_no_minutes() {
        assert_eq!(race_clock(22.928), "22.92");
        assert_eq!(race_clock(59.999), "59.99");
        assert_eq!(race_clock(60.0), " 1:00.00");
    }

    #[test]
    fn the_win_photo_time_reads_like_the_originals() {
        assert_eq!(race_clock(87.88), " 1:27.88");
        assert_eq!(race_clock(605.0), "10:05.00");
    }

    #[test]
    fn a_speed_follows_the_unit() {
        assert_eq!(speed_number(50.0, SpeedUnits::Metric), "180");
        assert_eq!(speed_number(50.0, SpeedUnits::Imperial), "112");
    }

    #[test]
    fn the_photos_layout_follows_its_frame() {
        use crate::viewer::photo_picture;
        for kind in [PhotoKind::Sprint, PhotoKind::Drag, PhotoKind::SpeedTotal, PhotoKind::Tollbooth] {
            for boss in [false, true] {
                let picture = photo_picture(None, kind, boss);
                let logic = PhotoLogic::for_trap(PhotoReport { kind, picture, ..PhotoReport::sample() });
                let expected = match (boss, kind) {
                    (true, _) => RIVAL_GROUP,
                    (false, PhotoKind::Tollbooth) => TOLL_BOOTH_GROUP,
                    _ => SPRINT_GROUP,
                };
                assert_eq!(logic.group(), expected);
            }
        }
        let photo = |kind| PhotoLogic::for_trap(PhotoReport { kind, ..PhotoReport::sample() });
        assert_eq!(photo(PhotoKind::SpeedTrap).group(), SPEEDTRAP_GROUP);
    }
}
