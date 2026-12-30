# Opponent route recovery on PC

## Restart after a stuck manoeuvre

The PC executable (proprietary, read for behaviour) selects the racer decision filter at
0x43A9A0 and updates the race filter at 0x4293D0 during 0x42AA80. The stuck test at 0x4115C0
requests a centre lane when it starts the override. The finish at 0x406830 and the race
restart at 0x42EF90 request a valid lane. Both modes use the same navigator at 0x422610.
Placement at 0x7862D0 searches with unit heading weight. The search at 0x785A00 excludes
decision connectors and, with the race filter, unmarked roads. At 0x777D30 the race
direction bit replaces the heading test before the navigator computes travel progress.
The reset cancels path finding at 0x770060, returning a path navigator to direction mode.
The valid lane request also snaps the lateral offset at 0x77BA80.

Six recoveries observed in three PC races (6.2.2, 1.3.1 and 21.2.2) held one target
for 122 physics samples at 60 Hz with a 15 m/s request, reverse gear and full gas.
The first normal update selected first gear and the cursor faced along a marked race
road in all six. This checks the transition and direction, without identifying every
candidate the search rejected.

## Off-path and rollover checks

The driving check at 0x4147D9 and 0x41491A through 0x414931 uses the
corridor test at 0x428B53 through 0x428B9B. A new road must reduce the
excursion outside the current corridor, which must already exceed two
metres. No periodic nearest-road override was found. Refreshing a path
every second and seeding the initial route at grid setup are host choices.

The reset at 0x6A481C through 0x6A487C tests the recorded point and
the proposed lane point in the track's two-dimensional frame. It walks
the same active lines as the road flag pass in [race barriers](race-barriers.md).
Only the enabled byte gates this check. The segment test at 0x722980
requires a nonzero determinant and includes both ends of each segment.
A hit skips the height query and leaves the original position intact.
