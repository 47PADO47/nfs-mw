//! The intro of a race: the steps between the racers standing on the grid and the countdown (`docs/specs/story-flow.md`
//! sections 1.1 and 1.2; `docs/specs/story-flow-2.md` F-01, F-03 and F-04). The rules are in
//! `nfsmw_career::story::race_life`; this module plays them: the message card, the tutorial and intro movies, and the
//! intro NIS, which starts at the race's start. [`drive`] is the stage machine both the intro and the outro run.

use std::collections::VecDeque;

use glam::Vec3;
use nfsmw_career::settings::Flags;
use nfsmw_career::story::{
    AfterIntroNis, IntroContext, IntroStep, StoryFields, after_intro_nis, intro_steps, nis_shell_steps,
};
use nfsmw_data::gameplay::{RaceStory, RaceType};

use super::{RaceSession, Stage};
use crate::scenes::world::WorldScene;
use crate::scenes::world::moment::heading_angle;
use crate::scenes::world::road::Spawn;
use crate::scenes::world::scene_space::Anchor;

/// Seconds the message card stays up: until the last of `SixDaysLater.fng`'s own scripts ends (`hud/message_card.rs`),
/// 4700 ticks.
pub(super) const MESSAGE_SECS: f32 = crate::hud::CARD_TICKS / crate::ui::TICKS_PER_SECOND;
/// The language label of the message card's text, the one `SixDaysLater.fng` carries: "SIX DAYS LATER..."
/// (`story-flow-2.md` F-04). The stand-in draws it when the install has no such package.
pub(super) const MESSAGE_LABEL: u32 = 0x290C_9B44;
/// The settings bits of the tutorials (`story-flow-2.md` F-03): drag `0x40`, speed trap `0x80`, tollbooth `0x100`.
const DRAG_BIT: u32 = 0x40;
const SPEED_TRAP_BIT: u32 = 0x80;
const TOLLBOOTH_BIT: u32 = 0x100;

/// A tutorial movie and the settings bit that says it has played (`story-flow-2.md` F-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::scenes::world) struct Tutorial {
    pub movie: &'static str,
    pub bit: u32,
}

/// Where a NIS scene stands: at the race's start, or where the player's car stands.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::scenes::world) enum Stand {
    RaceStart(Spawn),
    PlayerCar,
}

/// What a step asks of the world. The world starts it and reports what plays now.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::scenes::world) enum Cue {
    /// The message card of this message id.
    Message(i32),
    /// A movie, by name.
    Movie(String),
    /// A tutorial movie: its settings bit is set when it plays.
    Tutorial(Tutorial),
    /// A NIS scene with its camera track.
    Nis { scene: String, track: u32, at: Stand },
}

/// What plays now. `Idle` between steps: the next step starts as soon as the queue has one.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::scenes::world) enum Playing {
    Idle,
    /// The message card, with its text, for this many more seconds.
    Message {
        text: String,
        left: f32,
    },
    /// A movie plays: a tutorial, a story movie, or the movie a NIS takes as its argument.
    Movie,
    /// The NIS plays.
    Nis,
}

impl Stage {
    /// Grid placement queues the intro. Its first cue runs on the following update.
    pub(in crate::scenes::world) fn staging(&self) -> bool {
        matches!(self, Self::Loading { .. } | Self::Intro { current: Playing::Idle, .. })
    }

    /// The story must cover the old camera until the next cue takes over.
    pub(in crate::scenes::world) fn waiting_for_picture(&self) -> bool {
        match self {
            Self::Intro { current: Playing::Idle | Playing::Message { .. }, .. }
            | Self::Outro { current: Playing::Message { .. }, .. } => true,
            Self::Outro { current: Playing::Idle, steps, .. } => !steps.is_empty(),
            _ => false,
        }
    }
}

/// The world's side of a story sequence: it starts a cue, and says whether the movie or NIS that plays is over.
pub(in crate::scenes::world) trait StoryWorld {
    fn start(&mut self, cue: Cue) -> Playing;
    fn movie_over(&mut self) -> bool;
    fn nis_over(&mut self) -> bool;
}

/// Whether a sequence has more to do after this frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::scenes::world) enum Progress {
    Running,
    Done,
}

/// One frame of a story sequence (the intro or the outro). What plays ends when its time runs out (a message card) or
/// when the world says it is over (a movie or a NIS). When nothing plays, the next cue starts, until the queue is empty.
/// `dt` is the frame's real time.
pub(super) fn drive<W: StoryWorld>(
    world: &mut W,
    current: &mut Playing,
    dt: f32,
    next: &mut dyn FnMut() -> Option<Cue>,
) -> Progress {
    let over = match current {
        Playing::Idle => false,
        Playing::Message { left, .. } => {
            *left -= dt;
            *left <= 0.0
        }
        Playing::Movie => world.movie_over(),
        Playing::Nis => world.nis_over(),
    };
    if over {
        *current = Playing::Idle;
    }
    while *current == Playing::Idle {
        let Some(cue) = next() else { return Progress::Done };
        *current = world.start(cue);
    }
    Progress::Running
}

/// What the intro needs of its race while it runs.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct IntroEnv {
    /// The camera track the intro NIS passes to `NIS.Play` (`IntroCameraTrack`).
    track: u32,
    /// The tutorial due before the race, when the race runs one and it has not played yet.
    tutorial: Option<Tutorial>,
    /// Where the player's car starts: the intro NIS stands there.
    spawn: Spawn,
    /// The race is the NIS shell (16.8.1): its intro leads to the outro, not to the race.
    nis_shell: bool,
}

impl IntroEnv {
    pub(super) fn of(session: &RaceSession, seen_tutorials: u32) -> Self {
        let story = &session.origin.race.story;
        Self {
            track: u32::try_from(story.intro_camera_track).unwrap_or(0),
            tutorial: tutorial_of(session.kind, session.options.career).filter(|t| seen_tutorials & t.bit == 0),
            // The start marker, not a racer's spawn: an intro grid stands the racers off it (`nis_grid.rs`).
            spawn: session.origin.race.start.as_ref().map_or_else(
                || session.plan.iter().find(|plan| plan.grid_slot == 0).unwrap_or(&session.plan[0]).spawn,
                super::start::start_spawn,
            ),
            nis_shell: story.nis_shell,
        }
    }
}

/// The tutorial of a race kind, in a career race: drag, tollbooth and speed trap have one (`story-flow-2.md` F-03).
pub(super) fn tutorial_of(kind: RaceType, career: bool) -> Option<Tutorial> {
    if !career {
        return None;
    }
    match kind {
        RaceType::Drag => Some(Tutorial { movie: "drag_tutorial", bit: DRAG_BIT }),
        RaceType::Tollbooth => Some(Tutorial { movie: "tollbooth_tutorial", bit: TOLLBOOTH_BIT }),
        RaceType::SpeedTrap => Some(Tutorial { movie: "speedtrap_tutorial", bit: SPEED_TRAP_BIT }),
        _ => None,
    }
}

/// Pops the next intro step as a cue. A tutorial that is not due and a warp have no cue, and are passed over. A movie
/// with a NIS plays first, and the NIS then plays with no movie argument (`story-flow.md` section 1.2 rule 4).
pub(super) fn next_intro_cue(steps: &mut VecDeque<IntroStep>, env: &IntroEnv) -> Option<Cue> {
    loop {
        let step = steps.pop_front()?;
        match step {
            IntroStep::Tutorial => {
                let Some(tutorial) = env.tutorial else { continue };
                return Some(Cue::Tutorial(tutorial));
            }
            IntroStep::Message(id) => return Some(Cue::Message(id)),
            IntroStep::Movie(name) => return Some(Cue::Movie(name)),
            IntroStep::Nis { scene, movie: Some(movie) } => {
                steps.push_front(IntroStep::Nis { scene, movie: None });
                return Some(Cue::Movie(movie));
            }
            IntroStep::Nis { scene, movie: None } => {
                return Some(Cue::Nis { scene, track: env.track, at: Stand::RaceStart(env.spawn) });
            }
            IntroStep::WarpToStart => continue,
        }
    }
}

/// Where an intro that has run its steps goes: the countdown, or the outro of the NIS shell race.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum IntroEnd {
    Countdown,
    Outro,
}

/// The end of the intro (`story-flow.md` section 1.1 intronis): the prerace state, or the outro for the NIS shell.
pub(super) fn intro_end(nis_shell: bool) -> IntroEnd {
    match after_intro_nis(nis_shell) {
        AfterIntroNis::Prerace => IntroEnd::Countdown,
        AfterIntroNis::Outro => IntroEnd::Outro,
    }
}

/// Whether the intro of a race with the story fields `race` plays a NIS scene.
pub(super) fn has_intro_nis(race: &RaceStory, career: bool) -> bool {
    intro_plan(race, career).iter().any(|step| matches!(step, IntroStep::Nis { scene, .. } if !scene.is_empty()))
}

/// The steps of a race's intro, in the order they run (`story-flow.md` sections 1.1 and 1.2).
pub(super) fn intro_queue(session: &RaceSession) -> VecDeque<IntroStep> {
    // A restart goes back to the pre-race state, past the intro (`docs/specs/race-wrongway.md` section 3).
    if session.restarted {
        return VecDeque::new();
    }
    intro_plan(&session.origin.race.story, session.options.career)
}

/// The finale enters through a challenge, so it has no grid-loading step to queue
/// its story. Its movie belongs to the event, independent of the career completion flag.
pub(super) fn challenge_stage(story: &RaceStory, career: bool, finale: bool) -> Stage {
    if !career || !finale {
        return Stage::Running;
    }
    Stage::Intro { steps: intro_plan(story, true), current: Playing::Idle }
}

/// The intro steps of a race with the story fields `race`, played in the career when `career` is set. Every step comes
/// from the race's own fields: a message card only where the race sets `IntroMessageID` (`story-flow-2.md` F-04).
pub(super) fn intro_plan(race: &RaceStory, career: bool) -> VecDeque<IntroStep> {
    // The NIS shell race has no racing: its intro is its cutscene alone (`race_life::nis_shell_steps`).
    if race.nis_shell {
        return nis_shell_steps(&story_fields(race)).into();
    }
    let ctx = IntroContext {
        career,
        boss_race: race.boss_race,
        dday: race.dday,
        // Split screen is not in this build: no race is played in it.
        split_screen: false,
    };
    intro_steps(&story_fields(race), ctx).into()
}

/// The story fields of a race, as the rules read them.
pub(super) fn story_fields(story: &RaceStory) -> StoryFields {
    StoryFields {
        intro_message_id: story.intro_message_id,
        intro_movie: story.intro_movie.clone(),
        intro_nis: story.intro_nis.clone(),
        quick_race_nis: story.quick_race_nis.clone(),
        outro_nis: story.outro_nis.clone(),
        outro_message_id: story.outro_message_id,
        outro_movie: story.outro_movie.clone(),
    }
}

impl StoryWorld for WorldScene {
    fn start(&mut self, cue: Cue) -> Playing {
        match cue {
            Cue::Message(id) => {
                log::info!("race: the message {id} is shown");
                // The language table writes a line break as `^`.
                let text = self.language_text(MESSAGE_LABEL).replace('^', "\n");
                // The label has no text in the language table: the package's own string is what it shows.
                let text = if text.is_empty() { crate::hud::CARD_TEXT.to_owned() } else { text };
                let card = serde_json::json!({"id": id, "label": format!("{MESSAGE_LABEL:#010x}"), "text": text});
                crate::parity::career_trace::record("message_card", card);
                Playing::Message { text, left: MESSAGE_SECS }
            }
            Cue::Movie(name) => self.start_movie(&name),
            Cue::Tutorial(tutorial) => {
                self.note_tutorial(tutorial.bit);
                self.start_movie(tutorial.movie)
            }
            Cue::Nis { scene, track, at } => self.start_race_nis(&scene, track, at),
        }
    }

    fn movie_over(&mut self) -> bool {
        self.story_movie.take_finished()
    }

    fn nis_over(&mut self) -> bool {
        !self.nis.is_playing()
    }
}

impl WorldScene {
    /// One frame of the intro. The steps run on the grid, with the car held and the racers waiting; when the last one is
    /// over the countdown starts (or, for the NIS shell, the outro).
    pub(super) fn race_intro(&mut self, session: &mut RaceSession, dt: f32) -> bool {
        let env = IntroEnv::of(session, self.tutorials_seen());
        let Stage::Intro { steps, current } = &mut session.stage else { return true };
        let progress = drive(self, current, dt, &mut || next_intro_cue(steps, &env));
        if progress == Progress::Running {
            self.read_intro_nis(&env, steps.front());
            return true;
        }
        // The pursuit has no grid engine. The next running frame starts the chase.
        if session.challenge.is_some() {
            session.stage = Stage::Running;
            return true;
        }
        self.after_intro(session, env.nis_shell);
        true
    }

    /// Reads the scene of the step after the one that plays, so that it starts at once.
    fn read_intro_nis(&mut self, env: &IntroEnv, next: Option<&IntroStep>) {
        let Some(IntroStep::Nis { scene, .. }) = next else { return };
        let anchor = self.race_start_anchor(env.spawn);
        self.nis.read_ahead(&self.dir, scene, env.track, anchor);
    }

    /// Reads the scene a race's intro has, while the race loads.
    pub(super) fn read_first_nis(&mut self, session: &RaceSession) {
        if !self.rules.race_screens {
            return;
        }
        let steps = intro_queue(session);
        let scene = steps.iter().find(|step| matches!(step, IntroStep::Nis { scene, .. } if !scene.is_empty()));
        self.read_intro_nis(&IntroEnv::of(session, self.tutorials_seen()), scene);
    }

    /// The tutorials that have played: the career's flags, which its save keeps, and this world's own for a career race
    /// outside a career.
    fn tutorials_seen(&self) -> u32 {
        let flags = self.career.handle.with(|career| career.settings.flags.0).unwrap_or(0);
        flags | self.story_movie.tutorials_seen()
    }

    /// A tutorial plays: once per career, so the career's flag is set (`story-flow-2.md` F-03).
    fn note_tutorial(&mut self, bit: u32) {
        self.story_movie.note_tutorial(bit);
        self.career.handle.with(|career| career.settings.flags = career.settings.flags.with(Flags(bit)));
    }

    /// Carries on from the end of the intro: the countdown, or the outro of the NIS shell race.
    pub(super) fn after_intro(&mut self, session: &mut RaceSession, nis_shell: bool) {
        match intro_end(nis_shell) {
            IntroEnd::Countdown => self.start_countdown(session),
            IntroEnd::Outro => self.shell_outro(session),
        }
    }

    /// Starts the countdown (or the rolling start) on the engine that stands on the grid. The walls a race's intro scene
    /// kept down go up first.
    pub(super) fn start_countdown(&mut self, session: &mut RaceSession) {
        if !session.deferred_walls.is_empty() {
            session.walls = self.raise_race_walls(&std::mem::take(&mut session.deferred_walls));
        }
        let rolling = session.origin.race.params.rolling_start;
        if !rolling {
            let story = &session.origin.race.story;
            let intro = intro_plan(story, session.options.career).into_iter().find_map(|step| match step {
                IntroStep::Nis { scene, .. } if !scene.is_empty() => Some(scene),
                _ => None,
            });
            let scene = intro.as_deref().unwrap_or("GenericStart");
            self.nis.begin_countdown_audio(scene);
        }
        let opening_roll = session.plan.first().and_then(|player| player.rolling_speed);
        if let Some(speed) = opening_roll
            && let Some(player) = self.players.lead_mut()
        {
            player.roll_from_grid(speed);
        }
        if let Some(traffic) = self.traffic.as_mut() {
            for (id, plan) in session.plan.iter().enumerate().skip(1) {
                if let Some(speed) = plan.rolling_speed {
                    traffic.roll_racer_from_grid(id, speed);
                }
            }
        }
        let Some(engine) = session.engine.as_mut() else { return };
        // A scene moves the sun and can override rain. Racing reapplies the event's time of day and chance policy.
        if session.options.career {
            self.apply_career_environment(&session.origin.race.story);
        }
        let started = match rolling {
            true => engine.start_now(),
            false => engine.begin_countdown(),
        };
        session.stage = Stage::Running;
        if opening_roll.is_some() {
            self.race_goals(session);
        }
        let line = serde_json::json!({"event": session.event, "rolling": rolling});
        crate::parity::career_trace::record("race_countdown", line);
        self.race_events(session, started);
    }

    /// The NIS shell race (16.8.1) has no racing: its intro is its win, counted as a career win, and the outro follows
    /// (`story-flow.md` section 1.1 intronis, the NISShell exit).
    fn shell_outro(&mut self, session: &mut RaceSession) {
        if session.options.career {
            self.career_race_finished(&session.event, 1, session.cash_value);
        }
        super::outro::begin(session, true);
    }

    /// Plays a movie for a cue: the movie's start, or a warning and nothing playing when it does not open.
    fn start_movie(&mut self, name: &str) -> Playing {
        match self.play_story_movie(name) {
            Ok(()) => Playing::Movie,
            Err(e) => {
                log::warn!("race: the movie {name} is not played: {e}");
                Playing::Idle
            }
        }
    }

    /// Plays a race NIS for a cue: at the race's start, or where the car stands. A NIS that does not start is a warning.
    fn start_race_nis(&mut self, scene: &str, track: u32, at: Stand) -> Playing {
        let started = match at {
            Stand::RaceStart(spawn) => {
                let anchor = self.race_start_anchor(spawn);
                // The car stays on its grid slot: the scene only draws it, and must not stand it where the clip ends.
                self.play_nis_at(scene, track, anchor).inspect(|()| self.nis.keep_player_in_place())
            }
            Stand::PlayerCar => self.play_nis(scene, track),
        };
        match started {
            Ok(()) => Playing::Nis,
            Err(e) => {
                log::warn!("race: the NIS {scene} is not played: {e}");
                Playing::Idle
            }
        }
    }

    /// The anchor of the race's start: the start placement, stood on the ground and facing the way the car faces.
    fn race_start_anchor(&mut self, spawn: Spawn) -> Anchor {
        let at = spawn.position;
        let ground =
            super::grid::intro_ground(self.traffic.as_ref(), self.residency.collision(), spawn).unwrap_or(at.z);
        let forward = Vec3::new(spawn.heading.cos(), spawn.heading.sin(), 0.0);
        Anchor::facing(Vec3::new(at.x, at.y, ground), heading_angle(forward))
    }

    /// A game label's text in the current language; empty when no language has it.
    fn language_text(&self, label: u32) -> String {
        crate::i18n::game(label).unwrap_or_default()
    }

    /// The text of the message card that is up, if one is.
    pub(in crate::scenes::world) fn race_card_text(&self) -> Option<&str> {
        let session = self.race.as_ref()?;
        match &session.stage {
            Stage::Intro { current: Playing::Message { text, .. }, .. }
            | Stage::Outro { current: Playing::Message { text, .. }, .. } => Some(text.as_str()),
            _ => None,
        }
    }

    /// Draws the message card's stand-in, the package's text over a black screen, when the HUD has no `SixDaysLater.fng`
    /// to draw (`hud/message_card.rs`).
    pub(in crate::scenes::world) fn show_race_message_card(&self, ctx: &egui::Context) {
        if crate::hud::message_card_drawn() {
            return;
        }
        let Some(text) = self.race_card_text() else { return };
        let screen = ctx.content_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("story_card")));
        painter.rect_filled(screen, 0.0, egui::Color32::BLACK);
        painter.text(
            screen.center(),
            egui::Align2::CENTER_CENTER,
            text,
            egui::FontId::proportional(40.0),
            egui::Color32::WHITE,
        );
    }
}

#[cfg(test)]
#[path = "intro_tests.rs"]
mod tests;
