# The rival's races over the game

`InGameRivalChallenge.fng` lists the races against one rival, with the won ones crossed out. The page in the safe house is
in [career-blacklist.md](career-blacklist.md); this one opens over the frozen game in two places. Evidence:
[the provenance](../provenance/career-rival-races.md). Code: `crates/nfsmw/src/frontend/career_screens/rival_races.rs`.

## 1. Between two races **[exe]**

After a career race against a rival is won and its photo is answered:

| Races of this rival not won yet | What follows |
|---|---|
| None for rivals 2 through 15 | The rival is beaten: no page |
| Exactly one for rival 1, normally the final pursuit | The pursuit starts at once: no page |
| Any other count, including zero on a completed rival 1 replay | The page opens and Accept goes on with the next race |

The count includes the pursuit. The pursuit itself ends through the story flow and has no duel photo.

Back does nothing here, and the bar offers Continue only. A lost race never brings the page.

## 2. At the start point **[exe]**

Engaging the start point of a race against an unlocked rival opens the page instead of the race. Accept starts the races
of that rival from the first one; Back returns to the road.

## 3. What is on the page **[verified]**

The rows, their layouts and the crossings-out (`CROSSOUT_1` to `CROSSOUT_5`) have the names of the safe house page, so
both use one fill. Here a name is a group with the text and its shadow, and setting a group's text sets every string
in it. The package has no title and no name or bounty of the rival. Its pictures are a set of their own,
`RIVAL_NN_IG_GRAF` and `RIVAL_NN_IG_BG`. The message `0x34297CB0` opens it between races, `0xAF922178` at a start
point, which the package does not answer: Accept and Back are there from the start.

## 4. Choices of the remake **[ours]**

With a second player in the world there is no page: the race starts, or goes on, at once.
