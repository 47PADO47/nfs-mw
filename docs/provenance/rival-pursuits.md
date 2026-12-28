# Opponent pursuit evidence

PC 1.3. In the retained career run the pursuit task reported two distinct
pursuits concurrently for about 66 simulated seconds during the opening
Razor race (16.2.1). Both had race statistics disabled. Vehicle tracks
showed two police following each participant when the racers separated.
This proves concurrent chases in that run. It gives no general probability
or observed arrest frequency.

Read the CC0 reference AICopManager, AIVehicleCopCar and AIPursuit with
the PC police dossier. Target selection (0x426C90, 0x42F570, 0x429EF0)
uses the actual opponent count and a single non-human pursuit slot.
Contingent selection (0x424110) bounds the racer group. The race start
applies forced heat (0x60DE02). A successful offline arrest calls the
racer's busted procedure (0x600370 from 0x4446E2), stops racing and
updates the ranking. The player arrest presentation is separate.

PC event 16.2.3 also selected the rival before the player in a fresh
unassisted targeting trace. Holding the pursued opponent stopped near the
unit in a separate trial led to the offline busted call after five seconds.
This intervention tests the arrest path only. In a short 16.2.1 replay
only the player was targeted, and 16.1.1 had no target checks in the
sample. Target choice depends on the encounter.

## Scripted patrol entry

The PC request handler at 0x42E7B1 places the car on the ground before
activating it. Ground placement resets speed to zero at 0x686003–0x686007.
The patrol branch assigns its goal without supplying a rolling speed.
Ordinary lane patrols use the separate road-navigation placement at
0x430E23. This distinction also applies to the two requested patrols
in the prologue sprint.

In three original PC runs of 16.2.3, the first two patrols appeared at
the same two markers. One sample shortly after placement measured 0.16
and 0.22 m/s, followed half a second later by 8.49 and 5.80 m/s. The
first racer pursuit began between 16.15 and 16.28 seconds after green.
The observations establish a standing start, not a required chase time
or a guaranteed target. The recordings do not establish per-racer heat.

PC 0x432046 calls the idle patrol search on the car's update. At
0x42F570 the patrol checks players before eligible racers. The shared
check at 0x429EF0 tests sight and the reasons for pursuit. The separate
quarter-second clock of a cop already in pursuit does not gate the
idle search. The host resolves pending observations after vehicle contacts.

### Scripted bailout

The installed prologue sprint handler requests a bailout with both flags
set before suppressing new police. The PC event receiver at 0x62AC30
checks the radio flag separately and walks the full pursuit list when
the second flag is set. It calls slot 0x110 for each entry, with no test
of the target's driver type. The implementation at 0x4198E0 marks that
pursuit as bailed and notifies the manager. See also
[the race script](story-flow.md#prologue-sprint-police).
