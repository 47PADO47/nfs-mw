# Split Time

A race line that tells the gap at fixed points of the race. It uses the generic message group of the HUD, like the
lap time. The Player page's Split Time option switches it (`[player_options] split_time`).

## Split points

A sprint and a tollbooth race have one at every 25 percent, a circuit and a knockout at every 50 percent of a lap. Other
race types have none, and neither the start nor the finish is one. The end of a lap is one: its line comes after the lap time.

Each row of the leaderboard (the first four places) keeps the race time at which its racer passed a point: the first frame
in which the whole percent of the lap is a multiple of the spacing. A row keeps the first time per point.

## The line

- The player leads: when the second row passes a point, the line reads `+` and the time between the first and second row.
- The player does not lead: when the player's row passes a point, the line reads `-` and the time between the leader and
  the player.

The first line of the text is the language label `0x7771A159` (`SPLIT TIME`), the second the sign and the gap: `0.42` below
a second, seconds of two characters below a minute (` 1.42`), else minutes of two characters (` 1:02.34`).

The line stays for 3.2 seconds and has no icon. It has a script of its own for each case: `0xA19BB14C` ahead, `0x5230FAF6`
behind. A line that already shows goes first, and the gap waits until it is gone.

## Values of the option

On, Lap Record, Best Lap, Last Lap and Off. The original treats the first four alike; only Off changes anything.

The Custom HUD leaves the line out while its race strip shows the gap to the nearest rival, which says the same all the
time ([race.md](custom-hud/race.md)). Without that gap (the Minimal preset, a hidden strip) the line shows.

Not covered: the two HUDs of a split-screen race.
