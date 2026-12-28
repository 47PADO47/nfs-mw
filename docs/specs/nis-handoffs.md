# Scene sound and vehicle presentation

## Which recording plays

[PC, installed data] The PC selector table has 68 entries. A scene selects a
recording with the mask for its name, its track and its section. The sentence
records test parameters in different orders. Keep the event with its tests.

| Event | Recording | Parameters 1, 2, 3 |
| --- | --- | --- |
| 4000 | Start (4023) | scene, track, section |
| 4014 | Blacklist (4025) | track, section, scene |
| 4011 | Arrest or ending (4024) | scene, track, section |

Numbers in the first two columns are hexadecimal. In the Blacklist selector,
the numbered scenes use bits 0 through 15. The short 06 and 07 endings follow
their parent in the PC table and share its bit. The retail index has no take
for bit zero in this bank. Do not substitute another opponent's sound.
The fourteen arrest names are followed by their fourteen alternate versions.
Both sets use the same scene bits. Ending scenes use bits 17 through 20.
Use track bit 13 for these two banks. A restart chooses the same intro as the race would play. Complete playback uses section bit 0,
and countdown uses bit 2 where available. Never choose an unrelated take
when a selector is absent. See [the selector evidence](../provenance/nis-handoffs.md).

## Moving lamps

[PC, captures] The scene controls a vehicle's headlight group and police
light bar separately. The lamps travel with the visible body. While a scene
owns the vehicle, use the displayed pose and body tilt for flare vertices,
beam placement, light-bar illumination and visibility tests. Ignore any
trail history from the stationary simulation until control returns.
Release all overrides on scene exit.

## Photo pulse

[PC] During a two-racer event, ECameraPhotoFinish triggers a visual
treatment pulse using the current effect's own duration. The PC sound pause
function reached here returns immediately. Keep the stream running. The
sound control change is separate and its audible result remains unverified.
Use the installed `camera_flash` curve on real time. Each new trigger restarts it.
The two-racer intro uses a 0.2 s pulse at magnitude 1 in the PC install. The
pursuit's `uves_pulse` has the same graph with a different scale (0.6 s,
magnitude 4). If the camera effect is unavailable, keep normal brightness.
End it with the scene and leave the chase grade and heat history alone.

## Starts

[Installed data, PC code] The race saves each racer's position and direction
when the intro completes. Of the 14 dedicated Blacklist starts, 13 finish
with both channels pointing down the same road. Keep those world-space XY
coordinates and headings, including the side each driver occupies, on a
normal start, skip and restart. Use the existing road height checks. The
western duel (BL04) finishes with the cars facing each other. Keep its
planned start until the actual turn to the grid has been measured [ours].
The opening rolling start and quick-race substitution keep their own rules.

[PC captures, installed data] Race actors can enter the scene with headlamps
lit without a light event. Start the driver channels with headlamps on,
independently of free-roam automatic lamps. An explicit switch overrides this
until the scene ends. Keep the cop channels' own settings. If a race actor's
animation height misses both ground probes near its actual grid position,
retry the actor's road surface at the grid elevation. Require a drivable face
under the animated XY. The BL06 pair ends over 150 m below its road.

## Engine events

[PC handlers and installation] Each linked car retains its own nitrous
switch until the next event. Feed the installed exhaust system the animated
pose and the displacement of the current shot. Discard velocities across
cuts and drain the flames when the switch goes off. These inputs affect
presentation only. They consume no tank capacity and cannot launch a racer.

During the intro the normal driving simulation supplies no updates to the
opponent engine voices. Use the linked actors' displayed positions, their
own rev curves where present and otherwise the neutral-rev target and rate
(see nis-events-3.md). Interpolate the fraction between idle and red line.
Keep the player curve separate. Send the driver's scripted nitrous to the
car sound input. Return to driving telemetry when the scene ends.

## Wheel, ramp and object cues

[PC handlers, installation] Steering belongs to one channel. Convert the
event angle from degrees to turns and then to model radians. Use the
full three-dimensional speed for the strict 1 m/s threshold. Above it,
steer toward local travel in the wheel plane. Reverse the sign only for
negative forward velocity. Scale the angle
by 1 minus 0.016 times the absolute forward speed in m/s. Blend toward
the authored angle with a unit weight, then clamp to the vehicle limit.
Compute sideways slip at each wheel in its rolling frame, including yaw,
and combine it with longitudinal slip for the existing tyre smoke curve.
The same slip leaves tyre marks on the road, with the curve of the normal
tyres [PC pictures: dark marks behind both cars from 8.6 s of the opening].
Only the two front wheels change. The installed cues use weights 10 or 20.

A world geometry cue switches a named scenery group. Enable the normal
orientation or disable the group together with collision. Restore the
previous setting when leaving the scene, including a skip [ours].

Object play and stop need a bound model. Use the same event fields and
immediate collision child rule as ordinary object particles, evaluated
at the animated vehicle. An unbound system or absent marker emits nothing.
A nonzero instance belongs to one vehicle in one scene. Subsequent
emission follows its marker only for a tracking effect. A stop affects
only the matching instance. Never spawn a missing attachment at the
world origin. See [object effects](prop-particle-attributes.md).

## Prologue traffic and camera

[PC code and matched frames] The ICE dutch curve stores turns. Multiply the
sample by 65536 before truncation and wrap the result to a 16-bit angle.
Apply it to the view, with the opposite rotation on the camera's up axis.
The Rog and Razor close-ups change sides of the horizon at successive cuts.

[PC timeline and event handlers] In the encounter after Rog, five scene
traffic vehicles are released and reattached in seven intervals. Switch
from animation to the car body when the release fires. A later jump of the
authored channel must not change the free car's position or momentum.
Run the same channel handoff and collision steps as in the opening chase.
Resume the actual track on reattachment. Park the tilt and shake clocks
while released. Keep ambient traffic and race entrants outside that solver.

[PC frames] The BMW carries headlights in the sprint, Rog's introduction
and the encounter after Rog. The opposing racers in these shots have dark
headlamps. The opening chase lights both leads. These observed defaults
yield to explicit light cues. [Ours] Keep the parked player's brake and
reverse signals out of the animation. Both axles locked count as braking.
Attach the exhaust to the same visible pose as the car.

## Opening speech

[PC event and speech manager] The D-Day event in the opening chase
schedules D_Day with no speaker or arguments on the speech channel.
It plays alongside the cinematic stream. Use the installed speech
collection and the normal volume, scheduling and skip rules. A skip
also discards a pending request on the same frame.

## Opening crest

[PC timeline, observed positions] The two leads remain animated as they
cross the crest. The scene controls planar position while the suspension
can leave the road. Between launch and landing the measured fall in
vertical velocity is about 23 to 24 m/s per second for both vehicles.
In the air the original's noses tip down at a steady 25 degrees a second,
from 8 to 12 degrees up at the launch to 8 to 12 degrees down at the
landing, over both crests (14.5 s and 17.9 s).
[Ours] Let the front axle fly where the road falls away faster than that.
It leaves with the climb of the road under the car and falls with the mean
effective acceleration of this opening sequence. Once it is 5 cm clear, the
body turns nose down at that acceleration divided by the speed (the rear
follows the same arc a wheelbase later), which is 25 degrees a second here.
The road holds the rear up but never throws it: a touch does not stop the
turn. When the front lands, the rear falls to the road. A wheel hangs 10 cm
down at most. Clear the arc at a cut, detachment or landing.

### Landing on a downhill grade

[PC observation](../provenance/nis-landing.md) The channel steers the
two racers across the junction. Their pitch rates stay nearly constant
in the air even where the planar path slows down. The first tyre to
touch can turn the car about both the longitudinal and transverse axes.
The body can rebound before all four wheels settle.

[Ours] Keep the existing ramp launch. On a drop, once both axles clear
the road beyond wheel droop, carry vertical speed and pitch rate from
takeoff. Do not copy the bank below the car through the air. Let the
four contacts compress and extend separately. Apply spring, damper and
anti-roll forces to height and tilt, and let sideways tyre friction act
about the roll centre. Keep the channel's planar motion and heading.
Return to road support as the springs settle. Discard the response at
a relocation or release. Only grounded tyres can mark the road.

## Street furniture in the opening

[PC pictures] The cars on their clips knock over what they drive into: the
BMW goes through a bus stop at 9.4 s and its bin and sign fly past the
camera until 11 s. They are full bodies there.
[Ours] In each physics tick the placed bodies meet the street furniture
with their own speed. The furniture flies off, the car keeps to its clip.
The world's own tick is frozen during a scene, so the scene's tick moves the
furniture. Its contact sounds are dropped: the scene's recording has them.
