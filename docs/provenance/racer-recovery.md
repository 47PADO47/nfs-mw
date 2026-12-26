# Opponent route recovery on PC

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
