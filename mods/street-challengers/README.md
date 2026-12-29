# Street Challengers

Drive in solo free roam in either city. Look for the racer icon and a short offer.
Press Interact (Enter or D-pad Up by default) to race. Keep driving to pass.
The **Street Challengers** section in gameplay settings has an enable switch
and a minimum interval of 2, 5 or 10 minutes of driving. The default is 5.

- **Sprint** to the GPS destination. Take a shortcut and rejoin the road. Staying
  more than 110 m away for eight seconds forfeits the run.
- **Outrun** by 300 m along the road within a minute. A tie at the time limit or
  the end of the available road is a draw.
- A **+1 heat** offer pays more. Win or lose, that car gains heat, up to five.
  Only wins pay cash. Declines and draws cost nothing. Free roam outside a career is practice.
- A beaten driver can return after another encounter, with more skill and 50% more cash.
  Rematches last for this play session. Ace is a rare draw.

Open the console with F12 and enter `challenger` for a nearby driver, or use
`challenger Wes` for a hot outrun. `challenger go` accepts a visible offer and
`challenger status` prints progress. These commands use the same solo and world checks.

## Install and tune

Build this package as a release library. Place the library beside `mod.toml` in
a mod folder with `presets/racers.toml`. Requires the game's `nfsmw.races` 0.2.
Edit the roster and restart to change names, cars, skill, stakes and distances.
The `approach` field accepts `cruise` (ahead in traffic), `flash` (from behind)
and `pass` (come up fast and pass). Use a car folder id from the installed game.
A driver whose car cannot load tries the Golf GTI once. No other mod is required.

The native library receives scene ticks and controls the driver through the
[open-road API](../../docs/modding/road-runs.md). The host's data-only mod format
cannot run per-frame rules or register console callbacks.
