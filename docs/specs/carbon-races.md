# Races in Palmont

Part of [Carbon's city](carbon-world.md). A player who has NFS: Carbon finds three races of its city in Custom Race: two
circuits and a sprint. They are open from the start and run with the options of any custom race. Without Carbon nothing of this is there.

- **Code:** `crates/nfsmw-data/src/world/carbon/races.rs`, `walls.rs`; `crates/nfsmw/src/palmont/`;
  `crates/nfsmw/src/frontend/custom_race/` (`region.rs`, `tracks.rs`, `track_select.rs`).

## What is read

From the player's own `GLOBAL/ATTRIBUTES.BIN` and `GLOBAL/GAMEPLAY.BIN` of Carbon, whose `gameplay` class has the fields of
this game's ([gameplay races](../formats/gameplay-races.md)): `racestart`, `racefinish`, `Checkpoint`, `EventIconType`,
`NumLaps`, `TrafficLevel`, `RaceLength` and `Barriers`. Positions move with the city. Opponents, prizes, unlocks and the rest of
Carbon's career are not read: the opponents are those of a custom race that names none.

| Race | Carbon's collection | Kind | Walls |
| --- | --- | --- | --- |
| `palmont/2_1_1` | `race_bin_muscle/2_1_1` | circuit | 14 |
| `palmont/3_3_1` | `race_bin_tuner/3_3_1` | circuit | 12 |
| `palmont/4_2_2` | `race_bin_exotic/4_2_2` | sprint | 21 |

Both games name their races and gates alike. The names here start with `palmont/`, the event ids with `palmont.` (so records
and career events never meet), and the keys are hashed again as those of the [breakers](carbon-breakers.md) are.

**Choice of the races.** Opponents take the shortest road between two gates and do not look at the walls. In these three that
road crosses none of the race's own walls. It does in 14 of the 53 circuits and sprints of the city.

## Walls

As in this game, a wall is a [scenery group](../formats/maps.md): placements that are hidden and not felt until a race switches
the group on ([race barriers](race-barriers.md)).

- A race of Carbon lists its walls as signed 16-bit numbers: `n` is the group `BARRIER_SPLINE_<n>`. A negative number is read as
  this game's leading `*`, the wall turned round: read that way, the arrows of the walls seen in all three races follow the road.
- Group numbers start from 1 in both games. Carbon's get `0x4000` added, in the groups and in the collision instances, and
  its override indexes `0x8000`, as the overrides of the city have.
- The groups are called `BARRIER_SPLINE_PALMONT_<n>` here. Only groups with a `BARRIER_SPLINE_` name join, so the gates round
  Carbon's closed districts stay off.
- The places are Carbon's, the pieces are this game's: the models `XO_TRACKBARRIERPLAYER_1B_00` and `_1Z_00` with the flags of
  Rockport's own placements, so a setting or mod that changes the walls there changes these too. A piece of either game is
  8.02 m long and reaches from 0.23 to 6.04 m, so the chains stay closed and the collision of Carbon's walls fits what is seen.
  Carbon's models and pictures of them are not read.
- A group record of Carbon is `(2n + 0x18) & ~3` bytes, this game's `(2n + 0x17) & ~3`.

## The menu

The track list shows the races after those of the last Blacklist bin, and the region filter gets the entry Palmont between City
and All Regions. Both depend on the city being switched on when the list opens. A city that is switched on while the game runs
has its races after a restart, because the list of tracks is read once. The names are the rewrite's own. There is no picture of
the route. A network session does not offer the races, as the other players may not have the files.

## On the road

A race here shows what a race of the same kind shows in Rockport: flares at the finish, nothing at a checkpoint. The game has no
minimap file and no map picture with its route, so the Custom look draws the lap as a white line
([map](custom-hud/map.md)); the other looks show the city's map without it.

## Not done

Speed trap and tollbooth races, Carbon's canyon and drift events, shortcuts. What a win counts for is in
[Progress and story in Palmont](palmont-progress.md).
