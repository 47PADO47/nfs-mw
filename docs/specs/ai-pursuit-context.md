# Pursuit event context

Sources read: [dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw)
(CC0-1.0, decompiled), `AI/Common/AIPursuit.cpp` constructor, heat update and
task, `AI/Activities/AICopManager.cpp` restart reset and lockout,
`Gameplay/GRaceStatus.h` bin accessors, `AI/Common/AIVehicle.cpp` heat-table
selection, and generated `gameplay` field declarations. The sections marked
**[exe]** were also read in the PC executable; see the provenance record.
Read for facts; no code copied. Complements [ai-pursuit-heat.md](ai-pursuit-heat.md).

## Context selection **[decomp]**

Outside a race, select `pursuitescalation/heattable`. While racing an event whose
`PursuitRace` is false, select `racetable`; pursuit events retain `heattable`.
Loading, intro and result phases also retain `heattable` until actual racing.
Keep the same heat index for wave composition, backup, growth and rep rates.
Selection must happen before pursuit construction, including event
starts which run while the world temporarily takes its race session out.

Career events use the current career bin's heat bounds, except the epic pursuit,
which fixes both bounds at six. Quick races other than challenges use one to five.
Other contexts use their event bin's `BaseOpenWorldHeat` and `MaxOpenWorldHeat`.
With no bin these default to zero and ten, respectively. `UseWorldHeat` replaces
these with `ForceHeatLevel` and `MaxRaceHeatLevel`. Otherwise `MaxHeatLevel` can
lower the maximum. The generated PC class lacks `MaxRaceHeatLevel`; absence must
preserve the bin maximum instead of inventing a special event mapping.

Growth uses the selected row's `TimePerHeatLevel`. A loaded career profile adds
the bucket multiplier: challenges use index fourteen, other contexts use the
current career bin capped at fourteen. Without a profile the base row time
applies. `ScaleOpenWorldHeat` is constructor state in the reference; the inspected
growth code does not consume it, so it is not applied speculatively.

The epic pursuit resets unseen time every update; ordinary cooldown cannot end
it. The authored win trigger or a bust decides the event. This does not create
false ground sightings or reveal a hidden target to cop drivers.

## Integration policy **[ours]**

Console heat starts remain explicit development overrides: they may raise the
career maximum to the requested level. Automatic patrol and event starts clamp
to their context bounds. Explicit mod heat ranges retain priority except the
authored final-pursuit rule. A forced console heat is not an event identifier.
Special rows eight through ten remain available without assigning guessed event
semantics. A row's wave size, required evasion budget and active cop cap remain
separate values.

Leaving an event restores the open-world table and bounds for a continuing
pursuit. Restarting reconstructs its context from the same event parameters.
New original-game recordings are not required to test these state transitions;
their visual and route-level parity remains unverified.

## Installed field types **[decomp]**

The generated `pursuitlevels` schema stores `CollapseInnerRadius` and
`MaxCopsCollapsing` as `Int32`. Other formation scalar fields and the level
tuning fields consumed here are `Float`. Readers must decode the stored type
before converting an integer radius to runtime metres; accepting a float or
falling back to a default would hide an invalid or missing field.

## Statistics in a race **[decomp + exe]**

A chase keeps statistics: its clock, the cops that left it, the cops wrecked and
damaged, its rep points. They run in free roam and in a pursuit event. In any
other race they stand still from the race's start to its end, whatever the
chase does. The chase itself still runs: cops spawn, follow, ram and can bust.

Because the clock stays at zero, nothing that waits for the level's minimum
support delay arrives in such a race: no helicopter, no roadblock and so no
spike strip, no heavy or leader support. A cop that leaves the chase is not
counted as evaded and a wrecked cop is not counted at all. The number of cops
left to evade therefore never falls, no backup is called, and the wave is
topped up to its full size for the whole race. The helicopter and roadblock
entries of the race rows only matter for a chase that outlives its race. When
the race ends with the chase still on, the statistics start from zero there.

Such a chase pays no bounty. A wrecked cop gives no rep and no takedown line.
The career tests its pursuit milestones in free roam only, so a race's chase
moves none of them, including the evasion time, which would otherwise pass
with the frozen clock. The chase still goes into the rap sheet with its
infractions.

The rewrite's own Heat Level option starts a chase that escalates as in free
roam, so its statistics run. **[ours]**

## Start **[decomp + exe]**

Every start resets the police before the grid is set up, the first start as
much as a restart. A chase that is on ends without an escape or a bust; its
roadblocks, spike strips, helicopter and every cop car go. The car keeps its
heat, raised to the race's forced level when it has one. The cops are then
locked out, and the countdown runs inside the lockout. While it runs no cop
spawns and none stays.

How long depends on how the race was entered. A race started from a menu, with
a load of the world, is the original's startup race: its lockout is 60 seconds.
A race engaged in the world has none, and the world keeps its free-roam rules:
the lockout is the free-roam one, 120 seconds. A pursuit challenge has no
lockout. The same value applies to a restart and to the lockout after an
escape or a paid ticket inside the race.

The 911 call follows the same split. In a race engaged in the world the
free-roam call stays live: enough damage or enough hard traffic hits make it
and end the lockout early. In a race started from a menu those counters make no
call; instead the dispatcher reports the race when the lockout has less than 20
seconds left, which lets the cops in and starts the player's 911 timer. A
pursuit race has no such call. A D-Day event suppresses both kinds of
automatic report. The rewrite's fallback for unavailable speech follows
the damage and traffic rule only where that rule can make a call.
A scripted cop request or a chase that starts also ends the lockout.

The rewrite applies the reset to a race that keeps its ambient police. A race
with no police bars them as before, a pursuit event starts its own chase, and
the Heat Level option starts one at the green light. Races started by the
story inside a running world, by a mod, by the console or over the network
count as engaged in the world. **[ours]**

## Patrols in a race **[decomp + installed data]**

The patrol pass asks the player's current row for its patrol count and its
cars (see [the cop manager](ai-pursuit-cops.md), section 2). While the race
table is selected that row is the race table's row. The installed race rows
ask for two patrols at every heat level; the open-world rows ask for one at
levels 1 to 7. Their cars are the same at levels 1 to 5 and 7 and differ at
6, 8, 9 and 10.

A chase stops new patrols, except that one patrol is still wanted while the
race has an opponent.

The rewrite gives the patrols the rows of the selected table whenever the
context changes, and counts a race as having an opponent while one of its
racers is in the world. **[ours]**

## End of a race **[exe]**

When the race is over and the world is free roam again, the cops are locked
out for the free-roam time unless the player is being chased. A chase that is
on simply goes on, now with its statistics running.

## Restart

Restarting from a running race or from its results cancels the previous pursuit
before another grid is set up. Discard its sightings, escape progress, pending
spawns, arrest, helicopter, roadblocks, spikes and pending support. Keep the
car's saved heat and the race's selected settings. Reset the race's police
lockout as its start does (see "Start") and the challenge lockout to zero. A
scripted chase or a chosen heat level can start police explicitly. A longer
timeout in an ordinary race is a simulation setting. It does not set the
length of a visible cooldown bar in that race. See
[the HUD rules](hud-pursuit-state.md).
