# Provenance: traffic in a race

For [traffic-race-population.md](../specs/traffic-race-population.md). Static reading of the installed PC executable
(1.3, SHA-256 `80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`) on 2026-12-16 with a disassembler and
the project's decompiler. Behaviour only; no code copied. No run of the original was made for this page.

| Address | Role | Reading |
|---|---|---|
| `0x00439a10` | spawn attempt | order: budget, spawn point, next type, pool car, loading check, ground, activation, timers of the model |
| `0x0041ebd0` | budget gate | all vehicle instances less the idle pool cars, below 20; racers are not exempt |
| `0x00404f20` | race road test | true with no race status, a mode other than racing (value 1), no race parameters or no finish line; else bit 15 of the segment's flags |
| `0x005faf10` | has a finish line | the `racefinish` attribute is a non-zero reference |
| `0x005fef30`, `0x005fe840`, `0x00765240` | marking the race's segments | the searched path, the repeat with each shortcut masked, the looping leg, then 1 m steps past the last point |
| `0x00426500` | flush | argument 1 destroys every pool car and empties the pool; 0 deactivates the active ones; both redraw the ten type timers; the new-instance timer is not written |
| `0x0061dbe0`, `0x00630940`, `0x005ebbd2` | flush callers, release | race setup of the racers, the restart event, the manager's world-move notice |
| `0x0060aa50` | flush caller, park | restoring the start positions |
| `0x00426380` | pool car | first idle or loading car with the key; else, when the timer allows, a new vehicle that is deactivated at once |
| `0x00689820` | vehicle construction | fails when room cannot be made or the body limit is reached |
| `0x00687710` | making room | instances on hand plus new ones above 20, or model cost above the limit, pick idle vehicles that no owner holds; they are destroyed |
| `0x00410800` | the traffic manager's answer for a vehicle | holds its active and loading cars, gives up its idle ones |
| `0x0041ec20` | density | scene or cop request 0; racing: race density / 100; roaming 1; otherwise 0; times 0.75 with a pursuit |
| `0x0060dbd0` | race start | density from the race's level; the attribute `0x5E161BBA` replaces it when above 0; race type 2 sets 0 |
| `0x00686060` | vehicle step | writes the off-screen and on-screen times |
| `0x00750e20`, `0x00756660` | render and service of a car | a successful draw in a main view stamps the frame; the service packet's in-view byte compares the stamps |

That race type 2 is the drag race, and that attribute `0x5E161BBA` is `ForceTrafficDensity`, follow from the install's data
class (`docs/formats/gameplay-races.md`) and the known field hash.

Not read: the sort keys with which idle vehicles are given up, the model cost table, and why the renderer refuses to draw a car
in the view.

Rewrite: `ai/race_roads.rs` (marks), `ai/instances.rs` (idle cars, timer), `ai/population.rs` (order), `ai/spawn.rs` (the test
in the probe), `race/traffic.rs` (race start).

In two PC career sprint runs the manager continued to find acceptable road positions during the initial
wait for a type. In one run there were 33 successful probes before the first request for a vehicle.
A request can return a car still loading. Its first activation came about a second after that request.
