# AI road network, navigator and path finding

- **Spec:** [specs/ai-road-network.md](../specs/ai-road-network.md),
  [specs/ai-road-nav-trail.md](../specs/ai-road-nav-trail.md),
  [specs/ai-pathfinder.md](../specs/ai-pathfinder.md); data layout in
  [formats/road-network.md](../formats/road-network.md).
- **Sources read for the spec:** dbalatoni13/nfsmw (CC0-1.0, decompilation; read-only reference, no code
  copied): `src/Speed/Indep/Src/World/WRoadElem.h`, `WRoadNetwork.h`, `WPathFinder.h`, `TrackPath.hpp`,
  `TrackPath.cpp`, `World/Common/WRoadNetwork.cpp`, `World/Common/WPathFinder.cpp`, `World/Common/WGrid.h`,
  `World/Common/WGridNode.h`, `Misc/CookieTrail.h`, `Libs/Support/Utility/UGroup.hpp`,
  `Libs/Support/Utility/USpline.h` (header only; the body is not in the decomp), `AI/Gps.cpp`, and the call
  sites in `AI/Common/AIVehicle.cpp`, `AI/Actions/AIActionRace.cpp`, `AI/Actions/AIActionTraffic.cpp`.
- **Written:** 2026-10-09 (research only). **Implemented:** not yet.
- **Checked against the game by:** throwaway Python scripts over `TRACKS/L2RA.BUN` (not committed) that walk
  the `UGroup` tree and decode the records: record sizes equal count × element size for all five records;
  node and segment indices equal array positions; all profile indices valid; flag statistics, the junction
  structure (731 groups, 711 complete), lane and zone statistics, the grid's road-segment lists (every
  segment referenced), the Bézier hypothesis (arc lengths of 5,892 curved segments reproduce the stored
  lengths to 0.06 % on average), the zone and barrier tables (705 zones, 1,376 barriers consumed exactly) and
  the traffic-pattern zone hashes. A dead-end node lies 20 m from a position the decomp hard-codes in
  physics space, which confirms the coordinate space. Behaviour (navigation, trail, search) has **not** yet
  been compared with the running game.
- **Known gaps / differences from the original:** the spline tangent and curvature formulas, the lane
  offset sign convention against world geometry, the `LaneMap` segment flag, the road length / width scales
  and the zone `Data` fields other than the traffic-pattern hash are unconfirmed (see the open-question
  sections). Hole punching is marked unfinished in the decomp.
- **Not copied:** no decompiled text, no game data. Numbers in the docs are layouts, counts and tuning
  constants.
- **PC transition follow-up (2026-10-12, static):** Ghidra inspection of the original x86 PC executable
  (SHA-256 `80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`), using the PC symbol
  map only to identify routines, confirmed traffic endpoint carry-over in `PrivateIncNavPosition`
  (`0x7755a0`), the always-preserve-start result and far-node lane selection in `GetNextTraffic`
  (`0x774c50`), and handle scaling in `SetControlPos` (`0x76f140`). `EvaluateSplines` (`0x7753e0`)
  and its point evaluator (`0x773fd0`) also confirm linear interpolation and zero curvature on uncurved
  segments. The previous lane and both corridor
  endpoints become the next segment's start; its destination offset comes from its far-node profile.
  Synthetic tests exercise turns and changed zone indices. Installed-data tests measure all legal
  plain-road exits. These check the reconstruction; they do not establish visual or runtime parity.

### Traffic exit and lane at a junction

Spec: [specs/ai-road-network.md](../specs/ai-road-network.md) section 4.3. Read 2026-12-20 in the CC0 reference
(`World/Common/WRoadNetwork.cpp`: `WRoadNav::GetNextTraffic`, `WRoadNetwork::GetRightMostTrafficEntrance`,
`WRoadProfile::GetNthTrafficLane`, `GetNthTrafficLaneFromCurb`; `World/WRoadElem.h` for the handle and mirror
accessors) and in the PC executable above with Ghidra: `GetNextTraffic` (`0x774c50`) and
`GetRightMostTrafficEntrance` (`0x7749c0`). The PC code agrees with the reference on the order of the cases (dead
end, plain segment, target vector, random draw), on the absence of a no-traffic or one-way test for the plain
segment, on the two different lane totals used for counting from the curb, on the draw only being made with more
than one candidate, and on the entrance rule reading the mirror flag of the road entered for the far node of each
other segment. The earlier remake chose the right turn by the largest turning angle of the exit, counted the
last-resort lanes on the road left, and entered a junction before following a plain segment at the same node.

- **Checked by:** unit tests on a synthetic crossing (`libs/blackbox-roads/src/tests/junction.rs`) and the ignored
  installed test `real_install_rightmost_entrances_come_in_from_the_right` on the unmodified PC install: 541 road
  ends with an entrance, 496 of them the furthest-right arrival. The existing installed tests for dead ends and
  lane continuity still pass (6,740 runs, 17 dead ends; 6,739 transitions).
- **Not run in the original:** no capture of the running game compares the exit or lane a traffic car takes.

The posted speed's lane count ([specs/ai-traffic-obstacles.md](../specs/ai-traffic-obstacles.md) section 4.1) was
read in the same pass: `WRoadNetwork::GetSegmentNumTrafficLanes` in the reference and at `0x76dd30` on PC take the
larger count of the two end profiles.

### A racer keeps its lateral position (2026-12-21)

Spec: [specs/ai-road-network.md](../specs/ai-road-network.md) sections 3.2 and 4.4. Read in dbalatoni13/nfsmw
(CC0-1.0) at revision `80993f35224c61d2f1b135beba76c6f8234c7940`, `World/Common/WRoadNetwork.cpp`:
`WRoadNav::InitAtSegment`, `WRoadNav::InitLaneOffset`, `WRoadNav::SnapToSelectableLane` (all three overloads),
the end of `WRoadNav::GetNextOffset`; and the reset sites in `AI/Common/AIVehicle.cpp` (`ResetDriveToNav`),
`AI/Actions/AIActionRace.cpp` (`BeginAction`) and `AI/Actions/AIActionGetUnstuck.cpp`. The private 2026-12-20 racer
audit read the same routines on PC (`0x422610`, `0x777d30`, `0x777770`, `0x77ba80`). The rewrite now seats a racer's
cursor at the car's lateral offset snapped into a selectable lane and snaps the carried offset again on each new
segment. Police drivers and raw offsets (the grid layout walker) remain a known difference.
The [roadblock search](ai-pursuit-roadblocks.md#site-search) uses a separate rule for joining segments.

- **Checked by:** `libs/blackbox-roads/src/tests/offset.rs` (seat keeps the offset, per-segment re-snap on a
  narrowing road, preserved offsets carried unchanged), `ai/racer/restart_tests.rs`, the existing police offset and
  pursuit tests, and the installed regression cases `race-six-opponents`, `race-play-path` and `race-flat-scrape`.
- **Not compared with the running original:** the racers' lateral spacing has not yet been measured against a
  capture.

### Closest road with direction weighting

The PC closest-segment routine and the CC0 road network reference agree on how to score a directed
search. The two outer edges are interpolated separately. Only the part of the lateral offset inside
the road is removed before measuring three-dimensional distance. Direction scoring uses the chord.
A career grid exposed the previous loss of longitudinal distance at a road end. Tests cover a
collinear continuation, an asymmetric edge and stacked roads.

### Asymmetric traffic counts

PC 1.3 traffic admission (0x778820) counts from the opposite edge of the travel profile (0x76e890),
then resolves the ordinal from the centre (0x76e8e0). Also used by the random connector and
rightmost entrance tests (0x774c50, 0x7749c0). Cross-checked with the CC0 road profile methods.
Live directed probes on the construction bend rejected both forward segments ending at the
four-zone profile with middle index three and a leading shoulder. The preceding six-zone
profile admitted both forward lanes. A car already driving continued through the narrowing.
