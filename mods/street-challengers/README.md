# Street Challengers

Drive in solo free roam in either city. A mint arrow marks an approaching driver
within 120 m. It becomes a race arrow when you accept.
Press Interact (Enter or D-pad Up by default) to race, even while moving.
The driver tries to match your pace for 45 seconds. The offer stays up while you're close.
It appears within 45 m, hides past 75 m and returns if you catch up within 45 m.
Five seconds beyond 180 m or 30 seconds without returning ends the offer.
Driving away costs nothing and starts the usual wait for another driver.
The **Street Challengers** section in gameplay settings has an enable switch
and a minimum interval of 2, 5 or 10 minutes of driving. The default is 5.

- **Sprint** to the finish. Both maps and the trail show the main road. Shortcuts count.
  If you drive away from the course, a warning gives you time to rejoin.
  A minute away without forward progress ends the run in a draw without cash or heat.
  Resetting the car puts you back on the course. Rivals can take shortcuts and
  recover out of sight after 12 seconds without progress, or 6 seconds on the wrong bridge level.
- **Outrun** by the lead on the card (625 or 750 m) within 3½ minutes. A tie at the time limit or
  the end of the available road is a draw.
- Accept to see GPS right away. Match pace for the countdown. Both cars start at zero
  progress on GO. A bad lineup cancels without charging you.
- **Career stakes** are shown before you accept. Winning adds the prize and losing
  costs the stake. Hot drivers add the displayed heat either way. After GO, quitting,
  restarting, switching events, loading a save or getting busted counts as a loss.
  Declines and draws are free. Outside a career it's practice.
- Rewards follow the ordinary race prize at your Blacklist stage. A smaller wallet
  reduces both sides proportionally. With no cash, career offers wait until you have some.
- A beaten driver can return after another encounter, with more skill and 50% more cash.
  Rematches last for this play session. Ace is a rare draw.

Open the console with F12 and enter `challenger` for a nearby driver, or use
`challenger Wes` for a hot outrun. `challenger go` accepts a visible offer, `challenger decline` waves the driver on, and
`challenger status` prints progress. These commands use the same solo and world checks.

## Install and tune

Build this package as a release library. Place the library beside `mod.toml` in
a mod folder with `presets/racers.toml`. Requires the game's `nfsmw.races` 0.4.
Edit the roster and restart to change names, cars, skill, stakes and distances.
Set `difficulty` at the top of the file to scale all skill ratings and boosts together (1.0 by default).
Each driver's `base_boost` adds skill over the first five seconds (0 to 1).
Skill above 1 adds power and grip through the game's race assistance.
Each driver's `catch_up` controls help when behind and `ease_off` controls slowing down when
ahead. Both default to normal career strength (1.0). Set either to 0 to turn it off.
Outruns fade both settings to zero over the first minute or by a quarter of the target gap,
whichever comes first. This gives both cars room to build a winning lead.

The two `avoid` circles and `extra_avoid` favor roads that bypass tricky intersections.
`turn_penalty` discourages tight turns on a fast approach.
The schedule uses the ordinary [career prizes](../../docs/specs/career-economy-flows.md)
for each bin. `win_percent` and `loss_percent` set each driver's share.
The three tuning bands set heat increase, maximum offered heat, skill,
performance floor and boost for early, middle and late careers.
Use a radius of zero to disable a circle.
The `blocked` entries exclude the narrow service road in one direction and the short
detour in both directions. These affect challenge courses only.

The `style` number (1 to 8) keeps an installed combination of body kit, hood, wheels,
spoiler, paint and vinyl for rematches. `performance` sets the rating floor for the game's
race matching, capped just above the player's weakest rating. Drivers match installed Junkman parts when available. `meters` gives the desired route length. `outrun_gap` makes the race an
outrun, and `seconds_to_accept` sets how long the driver matches your pace each time you meet. The `approach` field accepts `cruise` (ahead in traffic), `flash` (from behind)
and `pass` (come up fast and pass). Use a car folder id from the installed game.
A driver whose car cannot load tries the Golf GTI once. No other mod is required.

The game log records each offer's outcome and each race result under `street.challengers`.
Release builds label these entries WARN because they filter out lower levels.
Setting `NFSMW_ROAD_LOG_DIR` also writes these lines to `offers.log` beside the race traces.

The native library receives scene ticks and controls the driver through the
[open-road API](../../docs/modding/road-runs.md). The host's data-only mod format
cannot run per-frame rules or register console callbacks.
