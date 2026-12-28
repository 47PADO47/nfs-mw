# Vehicle compound dispatch provenance

Spec: [vehicle-pair-dispatch.md](../specs/vehicle-pair-dispatch.md).

Read-only identity-confirmed PC inspection and isolated execution of
RigidBody::OnObjectOverlap at0x6998C0 confirms nested primitive-list visitation,
A preparation once per outer iteration, B preparation per inner pair, and immediate
ResolveObjectCollision calls at every admitted intersection. Seven synthetic cases
cover visitation, pose changes, body refusal, preparation failure and misses.
Separate execution of Geometry::Set at0x4876F0 confirms its centre is copied;
changing the source position leaves all176 local geometry bytes unchanged.
Both targeted functions match the selected D/E executable byte ranges despite the
different full executable hashes. Private code/bytes/results stay outside Git.

The game car-pair adapter previously discarded all but the deepest overlap. This
could suppress a later approaching corner/roof/bumper contact after an earlier
nonclosing overlap. The correction retains per-contact response and feeds every
successful callback to the traffic gameplay path. The existing prop dispatcher
uses a different refresh policy; this evidence does not certify that adapter or
complete global broadphase ordering. No new contact strength or damage constants
are introduced. The CC0 reference RigidBody agrees on nested dispatch and is used
for understanding; no original code is copied into the implementation.

## Grounded player and police pairs

Read the CC0 reference's RigidBody update, primitive construction and SAP grid
pruning. The sweep's earlier lower endpoint supplies the outer body. Checked the
original PC 1.3 grid on a staged side impact. The civic's radius was 3.48413 m,
the heavy SUV's 3.31865 m and the M3 GTR's 2.85150 m. The civic and SUV came
first on both axes and both were the first solver body. A sports unit with
radius 2.83890 m followed the player on the selected axis.

Compared the same pre-contact body states at the object callback (0x698650).
A 50 m/s approach to the civic produced one intersection in the original.
The rewrite matched the impulse and then pushed the car about another 14 cm
by processing a second overlap with the player's cached shape. Ordering the
two bodies matters even when no second impulse is emitted. A second placement
nearer the wall and a slower strike reproduced the extra separation.

The sweep orders endpoints before vehicle class checks. This also applies
when neither body belongs to the player. A synthetic compound contact
checks both registration orders and the side reported for each damage
event. No matched three-car crash or ambiguous-axis result is inferred.
