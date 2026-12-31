//! The race readout of `HUD_SingleRace.fng`: the place, the lap, the clock, the progress and the 3-2-1-GO group.
//! What each object is, and which names are not in the package, is in `docs/provenance/race-mode.md` section 9.

use blackbox_feng::{ObjectRef, PackageId, Runtime, fe_hash_upper};

/// The race information group: the position, time and lap backings, the clock and the strings on them.
const INFO_GROUP: u32 = 0xB1C5_ED0D;
/// The clock (`CurrentLapTime`) and its icon.
const CLOCK: &str = "CurrentLapTime";
const CLOCK_ICON: &str = "TIMER_ICON";
/// The place group (`POSITION_GROUP`): the place string above the number of racers.
const POSITION_GROUP: &str = "POSITION_GROUP";
const PLACE: u32 = 0x9C18_3BF8;
const RACERS: u32 = 0x3BBD_6268;
/// The group of the tollbooth milestone (the original's `Milestone_TollBooth`): not bound, so it stays hidden.
const LAP_GROUP: u32 = 0x1A09_1045;
/// The progress group: the number (`99 %`, or `2/4` laps) and its caption (`COMPLETE`, or `LAP`).
const PROGRESS_GROUP: u32 = 0xE3DD_CD09;
const PROGRESS: u32 = 0x9CB5_C95D;
const CAPTION: &str = "Complete_Text";
/// The caption's labels: `COMPLETE` for a sprint, tollbooth or speed-trap race, `LAP` for the others
/// (`docs/provenance/race-leaderboard.md` section 5).
const LABEL_COMPLETE: u32 = 0x59BB_1918;
const LABEL_LAP: u32 = 0x0000_BF9C;
/// The countdown group and the two strings of its text (the shadow and the face).
const COUNT_GROUP: &str = "321_GO_GROUP";
const COUNT_TEXT: [u32; 2] = [0xB969_E9EF, 0x2DA2_20AA];
/// The language label of the countdown's last step (`HUD_GO`).
const LABEL_GO: u32 = 0x6122_3AB5;
/// HUD_TOO_SLOW, for a missed free-roam camera target.
pub const LABEL_TOO_SLOW: u32 = 0x0FD7_F0B5;

/// Where the countdown is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Count {
    Three,
    Two,
    One,
    Go,
}

impl Count {
    /// The script of the group that plays the step (`THREE`, `TWO`, `ONE`, `GO`).
    fn script(self) -> u32 {
        fe_hash_upper(match self {
            Count::Three => "THREE",
            Count::Two => "TWO",
            Count::One => "ONE",
            Count::Go => "GO",
        })
    }

    /// The step's text: the number, or the language's GO (`HUD_GO`).
    pub fn text(self) -> String {
        match self {
            Count::Three => "3".to_owned(),
            Count::Two => "2".to_owned(),
            Count::One => "1".to_owned(),
            Count::Go => crate::i18n::game_or_error(LABEL_GO),
        }
    }

    /// The step of a countdown number the race raises (3, 2, 1); `None` for any other number.
    pub fn from_number(n: u32) -> Option<Self> {
        match n {
            3 => Some(Count::Three),
            2 => Some(Count::Two),
            1 => Some(Count::One),
            _ => None,
        }
    }
}

/// A line the HUD shows for a few seconds (the generic message group, `Hud_GenericMessage`): a lap time, a time bonus,
/// the race-over message, a cop car taken out. A new `serial` starts the line again.
#[derive(Debug, Clone, PartialEq)]
pub struct Message {
    pub serial: u32,
    pub text: String,
    /// The script the group plays and the icon beside the line.
    pub kind: MessageKind,
    /// The takedown the line tells, for a look that draws it as a card of its own.
    pub wreck: Option<Wreck>,
}

/// A cop car taken out, in the parts its line is made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wreck {
    /// The car's name in the game's language.
    pub car: String,
    /// The bounty it added, the multiplier included.
    pub bounty: u32,
    /// The multiplier: 1 for a wreck on its own, up to 3 inside the destruction window.
    pub combo: u32,
}

impl Message {
    /// A plain line.
    pub fn new(serial: u32, text: impl Into<String>) -> Self {
        Self::of(serial, text, MessageKind::Line)
    }

    /// A line played as `kind` says.
    pub fn of(serial: u32, text: impl Into<String>, kind: MessageKind) -> Self {
        Self { serial, text: text.into(), kind, wreck: None }
    }

    /// A cop car taken out (`docs/specs/hud-pursuit-takedown.md`).
    pub fn takedown(serial: u32, text: impl Into<String>, wreck: Wreck) -> Self {
        Self { serial, text: text.into(), kind: MessageKind::Takedown, wreck: Some(wreck) }
    }

    pub(super) fn use_imperial(&mut self) {
        if let MessageKind::SpeedTrap { mph } = self.kind {
            let unit = super::game_word(super::LABEL_MPH, "MPH");
            self.text = crate::i18n::t!("race-banner-speed-trap", speed = mph.to_string(), unit = unit);
        }
    }
}

/// How the generic message group plays a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MessageKind {
    /// The race's lines: the group's 3200 ms script, no icon.
    #[default]
    Line,
    /// A drag loss on return to the driving camera. Use the short script without a takedown icon.
    DragLoss,
    /// The line is initially metric. Keep the separately rounded value for an imperial HUD.
    SpeedTrap { mph: u32 },
    /// A free-roam miss uses the camera flasher without replacing its text with a speed.
    CameraMiss,
    /// The gap at a split point (`hud/split_time.rs`): the group's 3200 ms scripts, one for a player who leads and one for a
    /// player behind, no icon.
    Split { ahead: bool },
    /// A time (of a lap, a tollbooth's bonus, to the next tollbooth): the group's 2400 ms script and the clock beside it
    /// **[exe]**. The figures can change while it is up.
    Timed,
    /// The time runs out in a tollbooth race: a script that goes on for as long as the line is up, a faster one for the last
    /// five seconds, no icon **[exe]**. The figures change every frame.
    Hurry { last: bool },
    /// The player is busted: the group's flashing 3200 ms script, no icon **[exe]**.
    Busted,
    /// A cop car taken out: the group's 2400 ms script, and the takedown icon with its own 2400 ms script **[exe]**.
    Takedown,
}

impl MessageKind {
    /// The script of the group's player object, and the seconds it plays.
    fn script(self) -> (u32, f32) {
        match self {
            Self::Line | Self::Split { ahead: true } => (MESSAGE_SCRIPT, MESSAGE_SECS),
            Self::Busted => (BUSTED_SCRIPT, MESSAGE_SECS),
            Self::Split { ahead: false } => (BEHIND_SCRIPT, MESSAGE_SECS),
            Self::Hurry { last: false } => HURRY,
            Self::Hurry { last: true } => HURRY_LAST,
            Self::DragLoss | Self::Takedown | Self::CameraMiss | Self::SpeedTrap { .. } | Self::Timed => {
                (TAKEDOWN_SCRIPT, TAKEDOWN_SECS)
            }
        }
    }

    /// The script of the icon beside the line: its rest script when the line has no icon.
    fn icon_script(self) -> u32 {
        match self {
            Self::Line | Self::DragLoss | Self::Split { .. } | Self::Busted | Self::Hurry { .. } => ICON_REST,
            Self::Takedown => TAKEDOWN_ICON_SCRIPT,
            Self::CameraMiss | Self::SpeedTrap { .. } | Self::Timed => 0x609F_6B15,
        }
    }
}

/// The generic message group (`0xE0BA07EC`, its child `0x32A7A521` plays the scripts) and its two strings, the shadow and
/// the face, both named `0xDA768EA6` (so all objects of the name are taken).
const MESSAGE_GROUP: u32 = 0xE0BA_07EC;
const MESSAGE_PLAYER: u32 = 0x32A7_A521;
const MESSAGE_TEXT: u32 = 0xDA76_8EA6;
/// The script of the group that fades a race line in and out: 3200 ms, four colour keys (the others last 2400, 3200,
/// 3600 and 1200 ms; which one the game picks for each race line is not read) **[unconfirmed]**.
const MESSAGE_SCRIPT: u32 = 0xA19B_B14C;
const MESSAGE_SECS: f32 = 3.2;
/// The split line's script of the group for a player behind, as long.
const BEHIND_SCRIPT: u32 = 0x5230_FAF6;
/// The busted line's script of the group **[exe]**.
const BUSTED_SCRIPT: u32 = 0x9D73_BC15;
/// The takedown line's script of the group (2400 ms) **[exe]**.
const TAKEDOWN_SCRIPT: u32 = 0x8AB8_3EDB;
const TAKEDOWN_SECS: f32 = 2.4;
/// The scripts of the last seconds of a tollbooth race, from ten and from five, and their lengths **[exe]**.
const HURRY: (u32, f32) = (0x821E_6378, 1.2);
const HURRY_LAST: (u32, f32) = (0x4F79_CBA2, 1.2);
/// The message's icon beside the group (`Cops_TakenOut_Icon.tga` as authored) and the glow behind it, which the icon's
/// script cues. The takedown plays the icon's 2400 ms script; any other line puts it at rest **[exe]**.
const MESSAGE_ICON: u32 = 0x6DD7_54EC;
const MESSAGE_GLOW: u32 = 0xCAEC_9D04;
const TAKEDOWN_ICON_SCRIPT: u32 = 0x0013_FF94;
const ICON_REST: u32 = 0x0016_A259;

/// Only a Time Trial has a target. The first run has no earlier time to show.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TrialTarget {
    FirstRun,
    PersonalBest(f32),
    CarBest(f32),
    LastRun(f32),
}

/// What the race part of the HUD shows. `None` in `HudState` means no race.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RaceHud {
    /// The player's place, 1 for first, among `racers`.
    pub place: u32,
    pub racers: u32,
    /// The lap now and the laps in all, for a circuit or a knockout (the progress group says `LAP 2/4`); `None` for a
    /// sprint, a tollbooth or a speed-trap race (it says `COMPLETE 99 %`).
    pub lap: Option<(u32, u32)>,
    /// The seconds on the clock: the time left under a time limit, else the time since GO.
    pub clock: f32,
    /// How much of the course is done, 0 to 1.
    pub progress: f32,
    /// The countdown step now, while the group is up.
    pub count: Option<Count>,
}

/// The name hashes of the roots the race part shows.
pub(super) fn root_hashes() -> [u32; 4] {
    [INFO_GROUP, fe_hash_upper(CLOCK), fe_hash_upper(CLOCK_ICON), fe_hash_upper(POSITION_GROUP)]
}

/// The position and its separate backing occupy the left end of the readout.
pub(super) fn position_hashes() -> [u32; 2] {
    [fe_hash_upper(POSITION_GROUP), 0x4113_01E3]
}

/// The roots that show while a line is up: the message group, and the icon and its glow beside it (their own scripts
/// keep them clear for a line without an icon).
pub(super) fn message_roots() -> [u32; 3] {
    [MESSAGE_GROUP, MESSAGE_ICON, MESSAGE_GLOW]
}

/// The countdown group's name hash: it shows only while a step is up.
pub(super) fn count_hash() -> u32 {
    fe_hash_upper(COUNT_GROUP)
}

/// The tollbooth milestone group, held hidden.
pub(super) fn lap_hash() -> u32 {
    LAP_GROUP
}

/// Every object of the package with this name hash: two strings can share a name (a shadow and its face).
fn named_all(rt: &Runtime, package: PackageId, name_hash: u32) -> Vec<ObjectRef> {
    let Some(def) = rt.package(package) else { return Vec::new() };
    let guids = def.objects.iter().filter(|o| o.name_hash == name_hash).map(|o| o.guid);
    guids.filter_map(|guid| rt.find_guid(package, guid)).collect()
}

/// The objects of the race part, found once.
pub(super) struct Binding {
    place: Option<ObjectRef>,
    racers: Option<ObjectRef>,
    /// The progress group: its authored fade-in is a script on a message this build does not raise, so it is held at
    /// full alpha while a race runs (as the pursuit board is).
    frames: Vec<ObjectRef>,
    progress: Option<ObjectRef>,
    caption: Option<ObjectRef>,
    clock: Option<ObjectRef>,
    count_group: Option<ObjectRef>,
    count_text: Vec<ObjectRef>,
    shown_count: Option<Count>,
    message_group: Option<ObjectRef>,
    message_player: Option<ObjectRef>,
    /// The strings of the line (the object table keeps one per name, so both are found by their guid in the package).
    message_text: Vec<ObjectRef>,
    /// The icon beside the line (the takedown's).
    message_icon: Option<ObjectRef>,
    shown_serial: Option<(MessageKind, u32)>,
    shown_text: String,
    message_left: f32,
}

impl Binding {
    pub fn new(rt: &Runtime, package: PackageId) -> Self {
        Self {
            place: rt.find(package, PLACE),
            racers: rt.find(package, RACERS),
            frames: [PROGRESS_GROUP].iter().filter_map(|h| rt.find(package, *h)).collect(),
            progress: rt.find(package, PROGRESS),
            caption: rt.find(package, fe_hash_upper(CAPTION)),
            clock: rt.find(package, fe_hash_upper(CLOCK)),
            count_group: rt.find(package, fe_hash_upper(COUNT_GROUP)),
            count_text: COUNT_TEXT.iter().filter_map(|h| rt.find(package, *h)).collect(),
            shown_count: None,
            message_group: rt.find(package, MESSAGE_GROUP),
            message_player: rt.find(package, MESSAGE_PLAYER),
            message_text: named_all(rt, package, MESSAGE_TEXT),
            message_icon: rt.find(package, MESSAGE_ICON),
            shown_serial: None,
            shown_text: String::new(),
            message_left: 0.0,
        }
    }

    /// Counts the line's time down.
    pub fn advance(&mut self, dt: f32) {
        self.message_left = (self.message_left - dt).max(0.0);
    }

    /// The standard HUD consumes the same crossing event as the Custom HUD's feedback chip.
    /// Return whether the layout should keep the message group visible through its animation.
    pub fn show_message(&mut self, rt: &mut Runtime, state: &super::HudState) -> bool {
        if let Some(message) = &state.message {
            self.play_line(rt, message);
            return true;
        }
        for event in &state.events {
            let super::HudEvent::SpeedTrap { passed, .. } = event else { continue };
            if *passed {
                if matches!(self.shown_serial, Some((MessageKind::CameraMiss, _))) {
                    self.message_left = 0.0;
                }
                break;
            }
            self.play_line(
                rt,
                &Message::of(
                    state.events_frame as u32,
                    super::game_word(LABEL_TOO_SLOW, "Too Slow!"),
                    MessageKind::CameraMiss,
                ),
            );
        }
        self.message_left > 0.0
    }

    /// The split scripts animate position and opacity. Change only the tint on
    /// the script player so the shadow, fade keys and both text faces stay intact.
    pub fn trial_colour(&self, rt: &mut Runtime, state: &super::HudState) {
        let Some(player) = self.message_player else { return };
        let Some(MessageKind::Split { ahead }) = state.message.as_ref().map(|message| message.kind) else { return };
        rt.set_colour(player, if ahead { [80, 255, 140] } else { [255, 98, 85] });
    }

    /// Puts a line up when its serial is new, and keeps the group at full alpha while it plays.
    fn play_line(&mut self, rt: &mut Runtime, message: &Message) {
        if let Some(group) = self.message_group {
            rt.set_alpha(group, 255);
        }
        let same = self.shown_serial == Some((message.kind, message.serial));
        if same && self.shown_text == message.text {
            return;
        }
        for text in &self.message_text {
            rt.set_text(*text, &message.text);
        }
        self.shown_text.clone_from(&message.text);
        // Figures that run on keep the script they started, and start it again when it is through.
        if same && self.message_left > 0.0 {
            return;
        }
        self.shown_serial = Some((message.kind, message.serial));
        let (script, secs) = message.kind.script();
        self.message_left = secs;
        if let Some(player) = self.message_player {
            rt.run_script(player, script);
        }
        if let Some(icon) = self.message_icon {
            match message.kind {
                MessageKind::Takedown => rt.set_texture(icon, 0x0fe6_08e6),
                MessageKind::CameraMiss | MessageKind::SpeedTrap { .. } => {
                    rt.set_texture(icon, fe_hash_upper("SPEEDTRAP_FLASHER_ICON"))
                }
                MessageKind::Timed => rt.set_texture(icon, fe_hash_upper(CLOCK_ICON)),
                MessageKind::Line
                | MessageKind::DragLoss
                | MessageKind::Split { .. }
                | MessageKind::Hurry { .. }
                | MessageKind::Busted => {}
            }
            rt.run_script(icon, message.kind.icon_script());
        }
    }

    pub fn apply(&mut self, rt: &mut Runtime, race: Option<RaceHud>) {
        let Some(r) = race else {
            self.shown_count = None;
            return;
        };
        for frame in &self.frames {
            rt.set_alpha(*frame, 255);
        }
        if let Some(o) = self.place {
            rt.set_text(o, r.place.to_string());
        }
        if let Some(o) = self.racers {
            rt.set_text(o, r.racers.to_string());
        }
        self.progress_text(rt, &r);
        if let Some(o) = self.clock {
            let ticks = (r.clock.max(0.0) * 100.0) as u64;
            let seconds = ticks / 100;
            let text = match seconds {
                0..60 => format!("{}.{:02}", seconds, ticks % 100),
                _ => format!("{}:{:02}.{:02}", seconds / 60, seconds % 60, ticks % 100),
            };
            rt.set_text(o, text);
        }
        self.count(rt, r.count);
    }

    /// The progress group: `LAP 2/4` for a lapped race, else `COMPLETE 99 %` (the original's `%d/%d` and `%d %%`, the percent
    /// cut off to a whole number) **[exe]**.
    fn progress_text(&self, rt: &mut Runtime, r: &RaceHud) {
        if let Some(o) = self.caption {
            rt.set_label(o, if r.lap.is_some() { LABEL_LAP } else { LABEL_COMPLETE });
        }
        let Some(o) = self.progress else { return };
        let text = match r.lap {
            Some((now, total)) => format!("{now}/{total}"),
            None => format!("{} %", (r.progress.clamp(0.0, 1.0) * 100.0) as u32),
        };
        rt.set_text(o, text);
    }

    /// Starts the countdown step's script on its group when the step changes.
    pub(super) fn count(&mut self, rt: &mut Runtime, count: Option<Count>) {
        if count == self.shown_count {
            return;
        }
        self.shown_count = count;
        let (Some(step), Some(group)) = (count, self.count_group) else { return };
        for text in &self.count_text {
            rt.set_text(*text, step.text());
        }
        rt.run_script(group, step.script());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_race_numbers_name_the_countdown_steps() {
        assert_eq!(Count::from_number(3), Some(Count::Three));
        assert_eq!(Count::from_number(1), Some(Count::One));
        assert_eq!(Count::from_number(4), None);
    }

    #[test]
    fn the_scripts_are_the_package_ids() {
        assert_eq!(Count::Three.script(), 0x03c3_c2f7);
        assert_eq!(Count::Go.script(), 0x535);
    }
}
