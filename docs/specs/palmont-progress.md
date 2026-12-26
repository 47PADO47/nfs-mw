# Progress and story in Palmont

What a player who has Carbon's city joined ([Carbon's world](carbon-world.md)) can achieve there: races on the street, cash,
and a story of the project's own that is told in text messages and duels. None of this is a behaviour of either original game,
and none of Carbon's career, characters' lines or texts is used.

## Rules

- Without Carbon, or with the city switched off, there is no marker, message or file, and nothing else changes.
- The career of Most Wanted is not touched: no Blacklist result, race record, bounty or message slot. Only cash goes to it.
- The races of the city are open from the start ([Carbon's races](carbon-races.md)). The story adds messages, duels and cash.

## Races on the street

Each race has its marker and map icon at its start, entered within 10 m. It runs with the opponents the story
file gives and none of the career's own race rules but these two:

- **Skill.** The drivers are as good as the career's racers are now: the skill of `race_bin_NN/character1` of the rival that is
  next (none at the first), with the adaptive bonus of [career opponents](career-racer-matching.md). The story file gives the
  street and each duel a range for it, so the drivers of the duels stay in order at both ends. Without a career it is that of a
  medium quick race.
- **Catch-up.** That of [a career race](ai-racers-catchup.md), with the same bonus.

The bonus is read and never changed here. An opponent's car is still held to what the player's car can do. A race from the menu
keeps the difficulty chosen there.

A win pays the career that is played: more for the first win on a race, and
more with each rival beaten. A race from the menu pays nothing, as in this game, but its win counts for the story. It does not
use up the cash of the first win.

## The story

`crates/nfsmw/src/palmont/story.toml` holds all of it: people, messages, duels, cash and pace. It is a list of chapters.

1. A chapter opens when enough races are won and every duel before it is.
2. Its messages arrive one at a time.
3. Then its duel waits at the start of a race, whose map icon becomes a rival's. Entering that race starts the duel: one named
   driver, their car, and police when the chapter says so. A lost duel stays. After a won one the race is itself again.
4. The answers to the duel arrive, and the next chapter can open.

Messages come while the player drives in the city and the phone of the career would deliver too: no race, pursuit, call, open
screen or prompt. The career goes first. After one of its messages or calls the city's wait two minutes, and between two of the
city's there is one minute. During the prologue nothing comes. They are in the inbox on the tab of the messages without a voice.

## The file

`palmont.toml` in the `mods` folder of the career profile ([mod save data](mod-save-data.md)), which goes when the profile is
deleted. It holds the number of races won, the duels won, the messages that arrived with their state, and the wins and best time
of each race by event id.

- No file means nothing done, so older profiles need no change, and older builds ignore the file.
- What a race in the career brings is written when the career is saved, right after the profile, as its cash is part of that
  save. Leaving without a save loses both, so a duel is never won without its cash. A race from the menu and the state of the
  messages are written at once.
- It is written to a temporary file, flushed, that then replaces it.
- A file that does not read is kept as `palmont.toml.damaged` and the story starts again. A file of a newer version is left as
  it is, and nothing is counted.
- Without a loaded profile nothing is counted.

## Not done

The chapters after the third duel, a sale or gift of a car, tollbooth and speed trap races, and a safe house in Palmont.
