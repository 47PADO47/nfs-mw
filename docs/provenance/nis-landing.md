# Opening downhill landing

PC 1.3, the opening sprint. The scene position setter at 0x691110
preserves the vertical and tilt components of the body. The spline
step at 0x6B34A0 calls the wheel response at 0x6AE710. Its wheel forces
support the body along its up axis and retain pitch and roll torque.
See [scene vehicles](../specs/nis-events-3.md) and
[opening crest](../specs/nis-handoffs.md#opening-crest).

In one recorded PC run, over the second drop, the player's pitch rate
stays close to minus 23 degrees per second even as forward speed falls
from roughly 50 to 25 m/s. The opponent rolls from about minus 6 degrees
at touchdown to plus 11 degrees, then back past level. Camera keys 23
and 24 cover one continuous pan. A change of key in that pan is not a
vehicle relocation.

The host uses the installed chassis rates, body inertia and wheel
positions. For a rolling contact the estimated response time is
one quarter of the sprung period. It shortens linearly to the impulse
step by the last slip angle in the vehicle tyre curve (12 degrees).
This transition is a host approximation. The takeoff estimate, contact solver, friction limit and
return to ordinary road support are approximations. The observation
does not establish identical spring travel or roll on every run.
