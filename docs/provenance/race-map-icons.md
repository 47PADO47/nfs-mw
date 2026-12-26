# Race map icons

**[verified]** PC, 26 December 2026. Recorded the front-end objects at draw time in one
race of each type, three settled snapshots each. A visible player icon was the positive
control for each minimap. The checkpoint object stayed hidden in all 15 minimap samples.

| Event | Mode | Observation |
| --- | --- | --- |
| 15.1.1 | Circuit | Player and racers, no checkpoint |
| 10.2.1 | Sprint | Player and racers, no checkpoint |
| 15.3.1 | Lap knockout | Player and racers, no checkpoint |
| 2.4.3 | Tollbooth | Player, no checkpoint |
| 1.5.2 | Speed trap | Player, racers and three camera icons in each sample |
| 1.7.3 | Drag | Drag HUD with no minimap in three snapshots and a separate driving capture |

D-pad Left at 24 seconds opened no map in any of the six runs. No pause was requested,
the simulation advanced for the remaining eight seconds, and no world-map screen was
drawn. This agrees with the HUD shortcut being unavailable during races. These samples
do not establish the behaviour of every course or every frame near a gate.

**[ours]** The remake keeps its in-race map. The optional gate blip is shared by the maps,
including the expanded Custom map. The speed-trap camera pool remains independent.
