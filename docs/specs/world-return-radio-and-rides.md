# Returning to the world, police radio and opponent appearances

## Zone exits

[PC binary] The selected respawn collection provides both Position and Rotation.
For a stored position (x, y, z) the physics point is (-y, z, x). A rotation
of R degrees faces (-sin R, 0, cos R) in physics space. In render space the
heading is R degrees from +X. Keep the elevation for choosing the road layer.
See [safe house](career-safehouse-2.md) section 9 for marker selection.

The marker is independent of the entry sphere. Retain it when a menu covers a
running world and when the driver has yet to load. After a lot visit the lot is
the immediate destination. It does not replace the last safe house. A refused
entry must not change the stored destination. A bust returns to the safe house,
then the last visited zone, then the career start if neither exists.

## Lost contact

[PC binary] The radio reads pursuit sight and cooldown separately from the
individual observers. Music intensity has no role in this decision. At breakaway,
reacquisition and the dispatch time-expired request, discard waiting speech.
Let a line already playing finish under the usual channel priority rules.
The forced bailout has a separate stop-playback operation.

The ongoing search can advance its quadrant sequence on a vacant channel while
cooldown time remains, or when the pursuit is absent. Once the pursuit is gone
and the sequence has expired, the closing dispatch is eligible once outside
that branch. A still-present pursuit with status evaded does not itself satisfy
the outer check. Do not retain the last pursuit artificially for an extra frame.
See [police speech](ai-pursuit-speech.md) section 6.

## Generic racers

[PC binary] An AI car built without a preset starts with its stock ride.
Choose one of three equally weighted groups and draw parts in order.

1. Body, spoiler, base paint, wheels and rim paint.
2. Base paint, vinyl and its colour channels.
3. Body, spoiler, wheels, rim paint, tint, roof and hood, followed by group 2.

This changes appearance only. Keep the performance requests in
[career matching](career-racer-matching.md). Preserve preset rides and human
seats. The original tries a part up to 15 times. Generic AI rides skip the PEARL
paint brand and vinyl group 8.
[ours] Draw from the installed compatible catalogue. The renderer exposes three
vinyl colour channels of the four requested. Its catalogue and random stream
do not reproduce the original part sequence or all of its exclusions. Bound
the cached variants per car. If assembly fails, retain the same vehicle stock.

## Checking exit placement

Compare the physics body centre with the zone's exit placement. The drawn origin
depends on the car's pivot. The road surface can shift the body slightly during
settling. Require the car to face the exit heading, outside its own entry sphere,
with the engine running, a stationary start and the chase eye behind the vehicle.
Allow the destination collision to stream before checking a distant return.
