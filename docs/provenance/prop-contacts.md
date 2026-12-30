# Prop contact follow-up

The PC 1.3 executable confirms the non-awake integration branch, the
collision state's pair comparison in both directions, timer scale,
intensity comparisons, capacity and priority replacement. The CC0
reference at revision 80993f35224c61d2f1b135beba76c6f8234c7940 identifies
the flags and fields in RigidBody, SoundCollision and STATEMGR_Collision.
STICH_PlayBack supplies the separate queue and playing sample order.

The previous scenery loop skipped the sleeping branch. Collision audio
combined shapes only within one update and could prune the oldest
playing piece ahead of a queued piece at the same priority.
These are control-flow comparisons. Identical output waveforms and
full shared voice allocation are not established.

Three PC ramp crossings used the same upper exit at 40 m/s. In the
instrumented crossing, the world detach stimulus preceded three object
impact levels. Five new sections appeared, the car struck the centre
section and a later collision sent levels one and two to it. One
sleeping integration cleared nonzero velocity. The PC collision dispatch,
system selection and impact level loop confirm the inputs and gates.
The installed sequence packages distinguish ground and object systems.

## Placed activation and contact

2026-12-29. Inspected the PC 1.3 smackable trigger constructor, the world trigger manager's
rigid-body pass and box check, trigger dispatch, and the separate object impact and detachment
callbacks. The trigger sends a creation request when the full box enters. It is not a predicate
inside the collision response. Compared the two independent tests at the end of a broad upper
window with an offset physical pane. No change to box clipping, impulse thresholds or fragment data.

Ten controlled PC approaches with the stock 911 Turbo included a full run-up at
0.6, 3, 8 and 35 m/s. At the right end of the upper exit the first two did not
detach the window. At the other two speeds the five sections appeared after 21 and
5 simulation steps respectively. The next object hit replaced the struck section.
Starting inside the trigger can change the result at 3 m/s as the rest task changes
phase. In three additional free rolls the slowest stopped before the physical pane.
The other two opened the right end. These tests cover the opening and the sequence
of events, not the exact trajectories of all loose pieces.

### Activation timing

An inspection of the vehicle prediction and box preparation paths, checked
at the input of the box test during controlled approaches, separates the
activation pose from the subsequent rigid contact pose. The former retains
the starting axes. A vertical stop sign approached at 15 m/s activated on
step 11 (first commanded step numbered zero). Using the integrated car tilt
instead gave a physical impact on step 4. A side glass trigger had zero depth.

Inspection of the scenery constructor, bounds child lookup and signed
millimetre conversion identified an explicit centre marker. At the PC
contact solver a narrow sign used a centre offset of (-0.071, 1.218, 0.030)
metres, matching the marker position in its bounds. Its only physical
primitive was centred at zero. The test uses synthetic bounds.

The PC simulation loop, interval update and sorted traversal were checked
against the live input order of the object solver. On the first tick of
a broken bench the car started first on Z and three vehicle contacts came
before two debris contacts. A tall light assembly started first on X and
contacted another piece before the car. Ordering every fragment pair ahead
of every vehicle misses the former case.

### Support points on parallel debris

Inspected the PC box preparation and six-face test. The support point
uses the signed projection of the stored half-axis, the same projection
whose magnitude contributes to the overlap. In a direct replay using both
recorded boxes, the former independent sign test on unit axes picked a point
13 cm away on a loose seat. The next pair falsely touched a second foot.
Synthetic tests use an orthogonal basis with different rounded half lengths.

A bounded live probe of the PC game captured 912 face evaluations across
a bench, crates and shelter. Single-precision evaluation reproduced every
recorded overlap, normal and support point. Using extended intermediates
changed 564 overlaps and 46 points. This supersedes the earlier precision
assumption from isolated execution. Reading the placement, trigger storage,
trigger expansion and body orientation paths explained the remaining small
differences in the starting axes. Both rotation conversions together
reproduced the four initial quaternion components on 16 recorded placements.

The PC primitive builder combines quaternions before expansion. A rotated
crate primitive identified the difference from multiplying two normalized
matrices. On the shelter even one unit in the last place in a half length
changed the selected face. Bounds readers use a stored reciprocal scale.
The wall callback adds the push to both centre and travel. On the fourth
step of a seat impact the second wall saw travel of about (0.101, -0.011,
-0.305) m after a push, compared with (-0.132, -0.011, 0.293) m before it.
