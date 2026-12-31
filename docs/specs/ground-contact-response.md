# Ground contact response

Sources read before implementation: PC 1.3 executable hash recorded in
[pc-object-contact.md](pc-object-contact.md), isolated single-moment plane
response at `0x488830`, and CC0 reference revision `80993f35224c61d2f1b135beba76c6f8234c7940`
(`RigidBody.cpp`, `Collision.h`). Original bytes and inspection remain private.

Plane response uses the object moment iteration rule against a stationary,
immobile surface, with 16 iterations. Iteration zero records telemetry; later
iterations apply the fraction `i / 16`. Restitution affects output increments,
not temporary velocities. Report the accumulated normal impulse before
restitution. Reject a separating or stationary initial contact without waking
or changing the body. Temporary inertia uses `GROUND_MOMENT_SCALE`; restitution
is the length of the local normal multiplied by `GROUND_ELASTICITY`.

Ground friction is the body's `GROUND_FRICTION` multiplied by the actual
`simsurface.GROUND_FRICTION`. Cap kinetic friction at static before scaling.
Surface grip used by tyres is independent of body friction.

Visit enabled ground boxes before enabled point clouds, retaining at most 16
positive-penetration contacts in source order. Box corners visit the lower ring
(-x,+z), (+x,+z), (+x,-z), (-x,-z), then the upper ring in the same order.
The primitive's orientation and offset apply to each corner.

For root half dimensions h and body rotation R, define vertical extent
`depth = length((transpose(R) * up) * h)` and ceiling `position.y + depth`.
At world arm r, rotated centre c, angular velocity w and linear velocity v,
query tolerance is horizontal speed times fixed dt, plus
`max(w.x*(r.z-c.z) - w.z*(r.x-c.x) - v.y, 0) * dt + depth`.
Clamp first to at most ceiling minus point height, then to at least 0.25.
Query beneath that ceiling; a negative or zero tolerance supplies no contact.
Penetration must exceed 0.000001. Sort contacts by penetration, attempt the
deepest first and stop after the first successful response. Correct position
by the deepest retained positive penetration along its normal.

`NO_GROUND_COLLISIONS` suppresses queries without suppressing integration.
Ground contact count feeds sleep, so omitted clouds or changed traversal order
can affect resting orientation and cleanup eligibility.

Measured synthetic PC cases include centred impact, sliding, off-centre rotation,
tilted normals/inertia, elasticity, stationary and separating contacts.
Full live comparisons beyond the runs in [the provenance record](../provenance/ground-contact-response.md) remain open.

## Which points a car has

The points follow from the car's own bounds, like the shapes that meet walls ([vehicle-rigid-body.md](vehicle-rigid-body.md)).
Stock cars have no box for the ground: their boxes and spheres only meet the world and objects, and a cloud of sixteen
points, eight on each side, traces the side view of the body. The cloud is narrower than the padded body box, and its
lowest points lie higher, so a car clears a kerb that the corners of the box would hit. The box stands in only for a body
whose bounds name no usable shape. A bike's body double also keeps its box.

## Which cars skip it

The body of a car that no player drives does not meet the ground while all its wheels touch it and it met no other body
(car or world object) in the same tick. Barriers do not count as another body. Only its suspension then carries it over
kerbs, crests and ramp feet. The player's car always meets the ground.

## Which face a corner meets

A corner of a box and a point of a cloud are treated alike. A corner does not look for the highest surface under a ray. The body keeps the faces around it for its own terrain plane
([vehicle-ground-reference.md](vehicle-ground-reference.md)), and the corners are asked against that list, in the order
above. They share one face history: a copy of the body's own, so the first corner starts at the face under the body's
centre, and each later corner at the face of the corner before it. The body's own history does not follow.

- While a corner is still inside the kept face, seen from above, it stays on it, whatever lies over it. A kerb over a road
  face that reaches under it is not seen.
- Otherwise the list is searched from the corner raised by its query tolerance, with the rules of the terrain plane, and
  without a face there the last one is kept.
- Penetration is the signed distance from the corner to that face's plane.

## Loose scenery

[exe] The ordinary ground contact pass also handles loose props, including pieces released by a breakable
model. Prepare the body's terrain after object pairs and before its barrier response. Use the same
[region and face rules](vehicle-ground-reference.md) with no driver exclusion. Start the corner walk with
a copy of that body's selected face. A panel straddling a ledge can touch the upper surface at one end and
have no support at the other. The contacts that result determine both the impulse and the sleep test.
Keep each piece's history independent and clear it on restoration. Bodies without a collision world
still use their supplied ground queries.
