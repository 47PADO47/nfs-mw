# Rear grid road cursor

PC 1.3 builds the standing grid at 0x61DBE0. The grid setup calls
0x7862D0 with the reversed start heading and a direction weight of one.
The selector at 0x785A00 and the placement at 0x777D30 also serve the
roadblock builder, whose direction weight is zero. At 0x61E0FB each
unmarked opponent advances the cursor by seven metres. The alternating
side displacement uses its resulting direction.

In four seven-car starts, the first four placements use intro channels.
The rear slots show the road walk directly. In event 1.2.2 the lateral
offset changes at the join before the fifth car is placed. The grid cursor
starts without a trail, so its endpoints have no corridor inset. The test
compares horizontal positions as the original prepared each racer,
before any driver movement.
