# Progress in Palmont

What a player who has Carbon's city joined ([Carbon's world](carbon-world.md)) can achieve there: races and duels on the
street, and cash. None of this is a behaviour of either original game, and none of Carbon's career, characters' lines or texts
is used.

## Rules

- Without Carbon, or with the city switched off, there is no marker, message or file, and nothing else changes.
- The career of Most Wanted is not touched: no Blacklist result, race record, bounty or message slot. Only cash goes to it.
- The races of the city are open from the start ([Carbon's races](carbon-races.md)). Winning them opens duels.

## Races on the street

Each race has its marker and map icon at its start, entered within 10 m. It runs with four
opponents and none of the career's own race rules but these two:

- **Skill.** The drivers are as good as the career's racers are now: the skill of `race_bin_NN/character1` of the rival that is
  next (none at the first), with the adaptive bonus of [career opponents](career-racer-matching.md). The street and each duel
  have a range for it, so the drivers of the duels stay in order at both ends. Without a career it is that
  of a medium quick race.
- **Catch-up.** That of [a career race](ai-racers-catchup.md), with the same bonus.

The bonus is read and never changed here. An opponent's car is still held to what the player's car can do. A race from the menu
keeps the difficulty chosen there.

A win pays the career that is played: more for the first win on a race, and more with each rival beaten. A race
from the menu pays nothing, as in this game, but its win counts for the duels. It does not use up the cash of the first win.

## Duels

Three races are also run against one driver. A duel waits at the start of its race when enough races are won in Palmont and the
duel before it is won; the map icon of the race becomes a rival's. Entering the race starts the duel: one driver in the duel's
car, with police in the later two. A lost duel stays. After a won one, which pays more, the race is itself again.

`crates/nfsmw/src/palmont/street.toml` holds the opponents, the duels and the cash.

## The message

A career gets one text message in Palmont, on the first drive there: there are races, look at the map. It comes when the phone
of the career would deliver too: no race, pursuit, call, open screen or prompt, and two minutes after the career's own messages
and calls. During the prologue it does not come. It is in the inbox on the tab of the messages without a voice. Nothing else is
told by message; the map and the results of a race show the rest.

Older builds told a story in many messages. A career that has any of them gets no message, and they are not shown.

## The file

`palmont.toml` in the `mods` folder of the career profile ([mod save data](mod-save-data.md)), which goes when the profile is
deleted. It holds the number of races won, the duels won, the messages that arrived with their state, and the wins and best time
of each race by event id.

- No file means nothing done, so older profiles need no change, and older builds ignore the file.
- A career race and its cash commit together. The paired-save journal keeps the old and new progress alongside any garage
  change. The extensions are written first. Replacing the profile commits them. On interruption the next load or save
  restores the extensions for the profile on disk. A failed save keeps the earnings in memory for retry.
  Leaving without a save loses both, so a duel is never won without its cash. A race from the menu and the state of the
  messages are written at once.
- It is written to a temporary file, flushed, that then replaces it.
- A file that does not read is kept as `palmont.toml.damaged` and the progress starts again. A file of a newer version is
  left as it is, and nothing is counted.
- Without a loaded profile nothing is counted.

## Not done

A sale or gift of a car, tollbooth and speed trap races, and a safe house in Palmont.
