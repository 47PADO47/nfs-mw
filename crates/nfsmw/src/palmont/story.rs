//! Palmont's story as data (`story.toml`, `docs/specs/palmont-progress.md`): the chapters with their messages and duels, what
//! a win pays and the pace of the messages. What the player has done with it is [`super::progress`].

use std::collections::BTreeMap;
use std::sync::LazyLock;

use anyhow::{Context, Result, ensure};
use serde::Deserialize;

use super::drivers::Range;
use super::progress::Progress;

/// The story this build ships.
static STORY: LazyLock<Story> =
    LazyLock::new(|| Story::parse(include_str!("story.toml")).expect("the shipped story is checked by a test"));

pub fn story() -> &'static Story {
    &STORY
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Story {
    pub pay: Pay,
    pub race: StreetRace,
    pub pace: Pace,
    people: BTreeMap<String, String>,
    #[serde(rename = "chapter")]
    chapters: Vec<Chapter>,
}

/// Cash for a win outside a duel, and how it grows with the career.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pay {
    pub first_win: u32,
    pub win: u32,
    pub growth: f32,
}

/// A race started on the street.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StreetRace {
    pub opponents: usize,
    pub skill: Range,
}

/// Seconds of quiet driving before a message.
#[derive(Debug, Clone, Copy, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pace {
    pub arrival: f32,
    pub gap: f32,
    pub career: f32,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
struct Chapter {
    id: String,
    wins: u32,
    #[serde(default)]
    messages: Vec<Message>,
    duel: Option<Duel>,
    #[serde(default)]
    won: Vec<Message>,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Message {
    pub id: String,
    from: String,
    pub subject: String,
    pub body: String,
}

/// A race against one driver, at the start of one of Palmont's races.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Duel {
    /// The event id of the race.
    pub race: String,
    /// The driver, as the race writes names.
    pub name: String,
    /// The driver's car, by its folder.
    pub car: String,
    pub skill: Range,
    /// The heat level of the race, 0 (no police) to 3.
    pub heat: u8,
    pub cash: u32,
}

/// What the story does next.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Next {
    Message(&'static Message),
    /// The duel of a chapter waits at its race.
    Duel(&'static str, &'static Duel),
    /// More races have to be won, or the story is over.
    Nothing,
}

impl Story {
    fn parse(text: &str) -> Result<Self> {
        let story: Self = toml::from_str(text).context("reading the story of Palmont")?;
        let mut ids = std::collections::BTreeSet::new();
        for message in story.messages() {
            ensure!(ids.insert(&message.id), "two messages are called {}", message.id);
            ensure!(story.people.contains_key(&message.from), "{} is from nobody", message.id);
        }
        let mut chapters = std::collections::BTreeSet::new();
        ensure!(story.chapters.iter().all(|c| chapters.insert(&c.id)), "two chapters have one id");
        ensure!(story.chapters.iter().all(|c| c.duel.is_some() || c.won.is_empty()), "nothing to win in a chapter");
        let skills_fit = story.race.skill.is_valid() && story.duels().all(|duel| duel.skill.is_valid());
        ensure!(skills_fit, "a skill is two numbers from 0 to 1, the lower one first");
        Ok(story)
    }

    pub fn duels(&self) -> impl Iterator<Item = &Duel> {
        self.chapters.iter().filter_map(|chapter| chapter.duel.as_ref())
    }

    fn messages(&self) -> impl Iterator<Item = &Message> {
        self.chapters.iter().flat_map(|chapter| chapter.messages.iter().chain(&chapter.won))
    }

    /// The place of the message `id` in the story, which is its number for as long as the game runs.
    pub fn number_of(&self, id: &str) -> Option<usize> {
        self.messages().position(|message| message.id == id)
    }

    pub fn message(&self, number: usize) -> Option<&Message> {
        self.messages().nth(number)
    }

    /// The name of who sent `message`.
    pub fn sender(&self, message: &Message) -> &str {
        self.people.get(&message.from).map_or("", String::as_str)
    }

    /// What comes next for a player who has done `progress`.
    pub fn next(&'static self, progress: &Progress) -> Next {
        for chapter in &self.chapters {
            if progress.wins < chapter.wins {
                return Next::Nothing;
            }
            if let Some(message) = chapter.messages.iter().find(|m| !progress.has_message(&m.id)) {
                return Next::Message(message);
            }
            let Some(duel) = &chapter.duel else { continue };
            if !progress.has_won_duel(&chapter.id) {
                return Next::Duel(&chapter.id, duel);
            }
            if let Some(message) = chapter.won.iter().find(|m| !progress.has_message(&m.id)) {
                return Next::Message(message);
            }
        }
        Next::Nothing
    }

    /// `cash` for a player who has beaten `rivals` of the career's rivals.
    pub fn pays(&self, cash: u32, rivals: u8) -> u32 {
        (cash as f32 * (1.0 + self.pay.growth * f32::from(rivals))).round() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_shipped_story_reads_and_its_duels_are_on_races_that_exist() {
        let story = story();
        for chapter in &story.chapters {
            let Some(duel) = &chapter.duel else { continue };
            assert!(super::super::track_name(&duel.race).is_some_and(|name| !name.starts_with("race-track")));
            assert!(duel.heat <= 3 && duel.cash > 0, "{}", chapter.id);
        }
    }

    #[test]
    fn a_chapter_waits_for_its_wins_and_for_the_duel_before_it() {
        let story = story();
        let mut done = Progress::default();
        let mut heard = Vec::new();
        let mut hear = |done: &mut Progress| {
            while let Next::Message(message) = story.next(done) {
                done.deliver(&message.id);
                heard.push(message.id.clone());
            }
            heard.len()
        };
        assert_eq!(hear(&mut done), 2, "the arrival needs no win");
        assert_eq!(story.next(&done), Next::Nothing);
        done.wins = 50;
        assert_eq!(hear(&mut done), 4, "wins alone open one duel, not all");
        let Next::Duel(id, _) = story.next(&done) else { panic!("no duel") };
        assert_eq!(id, "pruitt");
        done.win_duel(id);
        assert_eq!(hear(&mut done), 7, "the answer to the duel, then the next chapter");
    }

    #[test]
    fn pay_grows_with_the_career() {
        let story = story();
        assert_eq!(story.pays(1000, 0), 1000);
        assert_eq!(story.pays(1000, 5), 1500);
    }

    #[test]
    fn a_story_with_a_mistake_is_refused() {
        let text = include_str!("story.toml");
        assert!(Story::parse(&text.replace("id = \"arrival-bets\"", "id = \"arrival-papers\"")).is_err());
        assert!(Story::parse(&text.replace("brandt = \"Todd Brandt\"", "")).is_err());
    }
}
