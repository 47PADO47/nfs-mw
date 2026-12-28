# Pursuit context integration

- Date: 2026-10-23.
- Spec: [ai-pursuit-context.md](../specs/ai-pursuit-context.md), complementing
  [ai-pursuit-heat.md](../specs/ai-pursuit-heat.md) sections 1 and 3.
- Reference: [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw), CC0-1.0,
  decompiled. `AIPursuit.cpp` constructor and growth update, `GRaceStatus.h`
  heat/bin accessors, `AIVehicle.cpp` heat table selection, generated `gameplay`
  declarations. Read for facts only.
- Implementation: authored Rust data readers and event-lifetime integration;
  no reference implementation copied or ported.

The runtime selects the race table for non-pursuit races before construction and restores the
open-world table when leaving the race. Wave, backup, growth and rep data use
the selected table. Heat bounds distinguish career events, quick races,
challenges and the final pursuit. Challenge limits come from the event's actual
bin fields; special heat levels do not identify an event by themselves.

Automatic pursuit starts obey context bounds. Development console heat starts
can raise the ordinary cap. The final pursuit fixes heat at six and cannot end
through ordinary cooldown. Growth adds a bucket multiplier only with a loaded
career profile; challenges use the last bucket.

Synthetic checks cover event maximum precedence, absent `MaxRaceHeatLevel`,
career/quick-race/challenge/final bounds, profile-dependent growth and explicit
development overrides. Installed checks inspect all ten rows of both tables and
keep wave size distinct from engagement budget. These are code and data checks,
not matched original/remake gameplay acceptance. No new original-game recording
was used. The unavailable PC `MaxRaceHeatLevel` field retains the bin maximum;
its getter implementation remains an evidence gap.

The generated `pursuitlevels` declarations identify `CollapseInnerRadius` as
`Int32`, unlike the floating-point outer radius. The reader preserves this
distinction; installed tests check the selected collection, field and decoded
type for every heat row before testing the resulting runtime tables.

## Race HUD and restart checks

PC v1.3 DetermineHudFeatures (0x57ca60), SetHudFeatures (0x57cdb0) and
PursuitBoard::Update (0x57aee0). The first routine branches on racing play
mode and the event's pursuit flag. An ordinary race selects position and
leaderboard features. The other branch enables the pursuit and milestone
boards. The cooldown meter belongs to the pursuit board. The ground radar
and separate busted warning have independent gates. The release HUD timer
still uses the pursuit's time remaining and the required time minus the
seven second sight window (0x4338e0 and 0x4338f0).

Checked Game_ResetCopsForRestart (0x60ab10) and the cop manager's reset
(0x43a200). The manager removes roadblocks, pursuits and active police, clears
suppression and sets the restart lockout. The challenge exception removes the
ordinary 60 second hold. World-only lockouts and pursuit outcomes are separate.
Cross-checks used the existing local CC0 reference for FEPkg_Hud, FePursuitBoard
and AICopManager. Installed gameplay data mark 16.2.3 as an ordinary event.

## Race statistics, start reset and end lockout (2026-12-21)

Spec sections "Statistics in a race", "Start" and "End of a race".

- Reference: the same CC0 sources, `AIPursuit.cpp` (the task that sets the
  statistics flag and advances the clock, the evaded and destroyed counters,
  the support, roadblock and helicopter requests), `AICopManager.cpp` (the
  restart reset, the lockout and the patrol pass), `AIVehicle.cpp` (rep and
  cost to state) and `Speech/SoundAI.cpp` (the 911 rule). Read for facts only.
- PC v1.3 executable, read in a disassembler: the pursuit task's statistics
  flag (0x443c05 to 0x443c3f) and clock (0x443cbe to 0x443cdb), the roadblock
  request's delay test (0x419507 to 0x419519), the cop manager's restart reset
  (0x43a200) and lockout (0x411410), and the return to free roam with its
  lockout (0x5fe3e0, the lockout call at 0x5fe4e7 to 0x5fe510). They agree with
  the reference.
- The race script's states were read from the script restatement in
  [story-flow.md](../specs/story-flow.md) and from the extracted pre-race
  handler: the reset runs in the pre-race state of every start.
- Implementation: authored Rust in the police state, the cop manager, the 911
  feed and the race start, restart and release. Nothing copied or ported.

Measured in the running original (PC v1.3, hooks on the functions above; a
race booted directly, and the first five events of a new career played in a
row by the game's own driver, about ten minutes):

- The cop reset ran when each event loaded and again in its pre-race state,
  eleven times in all, each time leaving 60 seconds of lockout with the race
  already on. These are menu starts. The timer counts down in simulation time
  through the intro and the countdown.
- Two pursuits ran inside those events, one for about 80 seconds and one for
  about 90. In every sample the statistics flag was off and the pursuit clock
  read 0.
- The return to free roam after the last event called the lockout with the
  race off and no chase on, and left 120 seconds.
- The two scripted cop requests of those events cleared the lockout first.

Checks: unit tests cover the frozen clock and the uncounted wrecked cop in a
race context against a pursuit event, the context rule for every event kind,
the three reset kinds with their lockouts, the escape lockout inside a menu
race, the end-of-race lockout with and without a chase, and the 911 feed of a
menu race (not free roam, awake for the last 20 seconds of the lockout).

Not verified: the 120 second lockout at the start of a race engaged in the
world was not measured; it rests on the startup race being unset for such a
race, which is inferred from the callers that set it (all menu starts). The
spoken 911 report of a menu race was not heard in a run, and no race in the
measured runs lasted long enough with the lockout running to reach it.

## Patrols in a race (2026-12-21)

Spec section "Patrols in a race".

- Reference: the same CC0 sources, `AICopManager.cpp` (the patrol pass: the
  wanted count from the global row, none during a chase except one in a race
  with an opponent), `AIPursuit.cpp` (the global row is the pursued player's)
  and `AIVehicle.cpp` (the race table while the play mode is racing and the
  race is not a pursuit race). Read for facts only. Not read in the PC
  executable.
- Installed data: the patrol counts and the cars of all ten rows of both
  tables, read from the unmodified install by the test
  `patrol_counts_and_models_differ_between_the_open_world_and_race_tables`.
- Implementation: authored Rust in the traffic population and the pursuit
  context command. Nothing copied or ported.
- Checked by unit tests (`race_patrol`) and by the installed test
  `loaded_race_patrols_follow_the_race_table`. Not run in the original.
