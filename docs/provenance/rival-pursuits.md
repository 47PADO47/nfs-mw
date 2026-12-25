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
