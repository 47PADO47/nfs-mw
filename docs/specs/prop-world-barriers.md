# Loose props against world barriers

After object contacts, resolve world collisions, ground support, drag and sleep, in that order. An awake detached prop that has moved can collide with the world unless
its linked rigid-body record sets `NO_WORLD_COLLISIONS`. Preserve the separate
`NO_OBJ_COLLISIONS` gate for object pairs.

Find resident eligible barriers near the body's current position, using the
larger of three metres and the primitive collection radius. Keep original
instance/group exclusion and order barriers by local point-to-segment distance.
Each enabled `PRIM_VS_WORLD` primitive is tested in authored order against each
barrier, represented by its full-height, zero-thickness vertical box. Use the
original displacement-aware box/sphere intersection, not outline ray probes.
The primitive travel is current minus previous primitive centre.

A barrier accepts a contact from its front unless marked two-sided. A primitive
with runtime `ONESIDED` still requires the front side even against a two-sided
barrier. Original sphere construction always sets this runtime flag; it is not
the serialized bounds mesh flag at the same numeric bit.
Translate the body out by the contact overlap before responding. Translate the
contact point too only when it belongs to the moving primitive. Subsequent
barriers for that primitive see its corrected geometry. Add each accepted
push to both the centre and the accumulated travel. This preserves the
start of the sweep when the next barrier chooses a side.

World response uses the linked `WALL_FRICTION`, `WALL_ELASTICITY` and
`WORLD_MOMENT_SCALE`. Multiply both friction coefficients by the contacted
`simsurface.WORLD_FRICTION`; kinetic friction cannot exceed static friction.
Restitution is the length of the body-local normal multiplied per axis by wall
elasticity. Use the existing sixteen-iteration plane reaction. Positional
correction still applies when separating and no impulse is produced.

This closes the missing barrier path for loose props, including parked cars.
Full instance triangle collisions and collision coverage outside resident packs remain separate gaps.
The original track has one fixed box in its metadata even though its collision packs contain none.

The original box intersection can also reject an axis-aligned zero-depth barrier
when its incident point lies outside the small body's vertical span, despite
apparent volume overlap. Controlled original-machine-code checks reproduce this
rejection. Preserve it in the OG path; do not disguise an enhanced intersection
fallback as an original behavior correction.

## World contact schedule and fixed boxes

[exe, verified] A scenery body starts its own step counter at zero on activation. Before testing
the world it must have moved, be awake and be free of its attachment. An object contact in
the current step takes precedence over the speed test. Otherwise, test every fourth step below
2 m/s, every second step from 2 to below 15 m/s, and every step from 15 m/s up. Use the squared
three-dimensional speed before world response. Check on multiples of the interval, including
zero. An untouched, stationary new fragment has yet to move. Advance the counter even when
the query is skipped. Do not thin out ground support, drag or the sleep decision.

[exe] Visit the track's fixed boxes before the barrier list. Each box tests all enabled
world primitives on the moving body. Resolve the overlap and apply the wall reaction before
visiting the next primitive. A fixed box can support a falling piece on its top, including
where there is no horizontal ground face. It does not contribute to the ground-point count.
The same box geometry is used by vehicles. See [track boxes](../formats/collision.md#fixed-boxes-in-the-track-metadata).
