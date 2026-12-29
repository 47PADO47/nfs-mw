# Resting props and repeated impact sounds

## Simulation

[exe] At the start of the physics tick, the sleeping body's integration
clears both velocities and the previous forces and torques. It does not
move or collect gravity. A later impact in that tick sees a stationary
body. This still applies to loose scenery that has gone to sleep while
its model is visible. Keep the existing support-count and speed tests
for entering sleep. Frozen and sinking scenery stay outside integration.

## Breaking scenery

[exe, install] A detached placement notifies its sequence before the
collision levels. An object impact goes to the object collision system,
then to the player and vehicle systems when applicable. It is not a
broadcast to unrelated systems. Ground and wall responses have their
own targets. An impact needs at least 1 m/s normal closing speed.
For an object, scale the owner's reported impulse per mass by 0.022369863.
Use closing speed with the same scale for a wall and 0.1 for ground.
Clamp to the unit interval. Send levels one through one plus the
truncated product of six and that value. A later impact may advance
the sequence again. The [activation box](prop-attributes.md#placed-trigger-and-physical-contact) governs entry into simulation.

The upper bus station window splits on detachment. Its five physical
sections must still be reachable by the car on subsequent ticks.
The old pane must leave the road reflection pass as well as the main
view. Do not remove all sections when the car strikes just one.
[install, verified] A second object impact on the right end section can replace it
with a narrow remnant. The same requests need not resolve for other sections.

## Collision sounds

[exe] For an incoming impact tagged SMOKABLE, check the still active
non-scrape impacts with that flag. A matching pair of physical objects
in either order, at most 0.25 seconds old, suppresses the new sound.
Allow the new impact through that check if its integer intensity is
above 70 and the previous one is below 70. Intensity is the clamped
magnitude multiplied by 127 and truncated. A row of identical props
still has distinct pairs. Do not group hits by material or effect name.
A prop hitting the environment pairs with the world.

[exe] Ten collision states are available. At capacity replace the first
lowest-priority state only for a strictly higher priority. An EVENT has
priority 10. For WALL or TWO_CAR use 8 for a player collision or 5 for
another CAR, plus one above intensity 100. Otherwise the player has 7,
reduced to 6 for SMOKABLE at or below 100. Another CAR has 4, raised
to 5 for SMOKABLE above 100. Remaining sounds have 3, raised to 4
for a SMOKABLE wall above 100.

[reference] When limiting collision sample pieces to 25, remove queued
pieces before sounding ones of equal priority. Visit queued pieces in
request order, and start surviving queued pieces in reverse order.

[adapter] Apply admission to the car mixer's physical impacts. A scrape,
a landing and a standalone scenery sequence have their own playback
paths. They do not occupy these ten slots in this implementation.
Sample playback starts on the first mixer update. Keep physical motion,
damage and particles independent of sound admission.

[Evidence](../provenance/prop-contacts.md)
