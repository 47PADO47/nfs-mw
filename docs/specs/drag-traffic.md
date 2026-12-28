# Scripted drag traffic

The drag race sets ambient density to zero. Its own traffic comes from the gameplay database.
The race owns sphere triggers with a pose, radius, character, target marker and speed in mph.
Read the vehicle from the character. Preserve the order of the race's random list, including
repeated vehicle types. Some triggers are outside that list and use their own character.

Build a list of the characters referenced by the random triggers when the event starts.
Shuffle this list in offline play. In network play preserve its order. When the player enters
a trigger for the first time, take the next character in sequence for a random trigger, cycling
at the end. Use the trigger's pose, target and speed even when it takes a different character.
A fixed trigger does not move this cursor. Check the player's predicted position one tick ahead
against the sphere expanded by the body radius and that tick's travel. Opponents cannot fire a
trigger. Restart clears both the used triggers and the character order.

Preload the cars before the countdown. Place each physical car on the ground at its trigger
heading with the configured rolling speed. Give it a traffic navigator towards the target and
a fixed speed request on both streets and highways. Ordinary traffic density, lane sampling,
speed variation and the four-second ambient creation timer do not control these cars.
Keep real collision response, rendering and traffic sound. Remove surviving cars at race teardown.

The crossing in 1.7.3 runs alongside the normal traffic list. When the player reaches the first
plane of the traffic character, place the installed tractor at its separate spawn at 30 mph and
give it the finish marker as a target. The regular vehicle loader supplies the matching trailer,
hitch and collision bodies. At the second plane stop this tractor with the brakes. A new car that
reuses a render slot cannot receive that stop. Neither plane consumes a random character. Restart
clears both decisions. Use the existing metre-thick slab across the installed trigger width and
sweep the player's body over a tick **[ours]**.

The host uses its own seeded shuffle and road navigator. Other event-specific handlers can use
different speeds, triggers and markers. See [the evidence](../provenance/drag-traffic.md).

A trigger can sit below its road. Resolve nearby ground first, then retry with the full vertical
search if that fails. The downward probe covers from 1000 m above the marker to 2 m below it.
The existing drivable collision surfaces remain authoritative for placing the car.
