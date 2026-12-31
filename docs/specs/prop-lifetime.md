# Scenery and detached-part lifetime

Sources: the user's hashed PC 1.3 executable, isolated lifecycle routines, and
the CC0 reference `SimModel.cpp`, `DrawVehicle.cpp`, `SmackableRender.cpp`.
No original code or installation data is distributed.

Placed scenery can start a temporary simulation on [trigger entry](prop-attributes.md#placed-trigger-and-physical-contact), before physical contact. Its positive
`KILL_OFF_SCREEN` countdown is loaded when simulation starts, reset to the
attribute value while visible, and decremented while invisible. Expiry uses a
strict negative comparison. Zero/negative values disable this task. Visibility
comes from the model's render visibility; the rewrite uses its current bounds
against the player camera frustum on each fixed tick. Occlusion/LOD visibility
equivalence remains open.

A detached vehicle part instead accumulates invisible time, resets it to zero
while visible, and releases the model when time is strictly greater than the
positive allowance. Releasing a parent releases its children. Removing a child
does not restore the parent's hidden mesh or spawn another load.

[exe, verified] A placed object still attached after activation can return to waiting for its
trigger. Its rest task runs at 6 Hz from activation. At rest the first check subtracts the
task interval from the 0.125 s delay. The next check sees an expired delay and ends simulation.
The attachment prevents dropout. A subsequent trigger entry can start the simulation again.
This matters when crossing a large trigger slowly, before touching an offset shape.

For a sleeping, unattached scenery body without a new object contact, the
same 6 Hz task checks the 0.125 second delay. At a check it resets the
delay for motion or contact, subtracts the interval for a positive delay
at rest, or ends simulation if the delay has already elapsed. Live PC checks
on loose cans and cones occurred ten simulation steps apart at 60 Hz. A positive `DROPOUT[0]`
starts a sinking phase only while the body is off-screen (a rewrite gate: a visible
prop that comes to rest keeps its pose, so a displaced prop never snaps back in view): disable modeling/triggering, move the body downward by
`dt * DROPOUT[1]` per update, then kill the simulation when its remaining time is
nonpositive. A body with no dropout may retain its final pose as static scenery;
its simulation offscreen countdown stops. Subsequent contact can reactivate it.
Detached parts retain their separate model offscreen task after resting.

Here "detached parts" means vehicle parts (`DrawVehicle::Part`), not every
child model. **[decomp]** Scenery fragments spawned by a breaker use the same
placeable-scenery model as other dynamic scenery. Their simulation-owned
offscreen countdown stops when they settle without dropout. They remain at
their final pose until reactivated, explicitly killed, or released with their
parent. They must not inherit the vehicle-part invisible-time accumulator.
Fragments requested with `NoPhysics` never begin a simulation and therefore
never activate its offscreen, rest, dropout or off-world cleanup tasks. Their
event sequencer and parent ownership still work normally.

The visible-dropout adapter keeps a resting simulation's cleanup task pending
while it is visible, so looking away later can start the sink. It must not
permanently disable that task merely because the object rested in view.

**[decomp]** Hiding a scenery model (`EHideObject` or a fragment's `HideParent`)
ends its drawing and detaches its simulation. The smackable's detach callback
kills that physical simulation. The logical model, its event state, hidden
parts, consumed-breaker flag and child ownership remain; this is not model
release or placement restoration. Its hidden parent must neither collide nor
run an offscreen countdown that later rebuilds the intact structure. Sequences
and physical children continue independently. An explicit `EKillObject` releases
the model and children and may restore its original placement as before.

`ALLOW_OFF_WORLD=false` kills a simulation after one continuous second with an
invalid world position or with its entire bounding sphere below the queried
world height. A valid position resets this clock. The rewrite adapts this to a
downward world-face query; the original cached `WWorldPos` behavior is separate.

The placed scenery model's destructor clears its spawner's model reference and
its scenery override hide bit. Thus releasing that model restores the original
placement. This is not a `RESPAWN_TIME` countdown: that attribute is retained, but
no read of its key was found in the inspected PC executable. The rewrite restores
released placements and removes released fragment bodies from collision and draw
registration.

## Placements on destroyed structures

A rewrite rule, not measured from the original. Toll plazas place a lamp and a
stop sign on each booth's roof and barrier arms on its sides as separate
placements. A booth collapse knocks them loose, and debris can keep them moving
past their eight-second offscreen allowance. Restoring the placement then would
put a lamp back on a roof that no longer exists, hanging in the air until the
section reloads.

When a placed model is released (offscreen expiry, off-world expiry or
`EKillObject`), compare its placement box with the placement boxes of the other
placed models. It rests on one when the boxes touch (0.25 m tolerance) and it
starts at least 0.5 m above that model's base; props standing on the same
ground beside it never qualify. Where at least one support overlaps the
footprint, ignore candidates across a horizontal gap. The tolerance still
covers side-mounted arms without a base underneath. If none of the supports is still in place
(visible and within 0.5 m of its placed position), suspend the restoration.
This applies even when the lower object is still moving or has fallen elsewhere.
Keep the upper object out of drawing and collision until a support returns.
Resolve pending placements from the bottom up as supports are restored.
When a structure disappears, wake unattached sleeping objects left on it
without a second supporting base. Let them fall under their own physics.
An attached object still needs its own breakaway impulse.
Sections that unload keep their hidden overrides until the normal reset. This covers a stop sign that stood on the booth's lamp after the
lamp was knocked off. A placement that also rests on a model still in place (an
arm reaching the next booth) is restored as before. Installed check: every toll booth on the track, with
nobody looking, leaves nothing at its original pose over the collapse.

## Streaming and destroyed structures

**[decomp]** Streaming has a separate, section-scoped restoration policy. Before
unloading a section, the PC game records the time and each spawner's scenery
override hide bit. Unloading releases models and children, but does not mean the
placements become intact. Reloading within 180 simulated seconds preserves the
hidden spawners. A preserved hidden spawner starts without an active sequence,
simulation or detached children: it must not repeat a collapse, blast or cop zone.
Only when `unloaded_at + 180 < now` can a reload forget those bits; equality still
preserves them. The race status's `ActivelyRacing` latch bypasses that expiry
check; an ordinary free-roam pursuit does not. Time continues advancing;
the gate does not pause the elapsed-time clock.

Every placement that is drawn has its body and its trigger, whatever is loaded beside it. **[ours]** Should two loaded
placements have one id, the later takes the id of a prop without a placement (its tile and place in it) and the log
names it. It must not be left out: a breaker without a body is still drawn and marked on the map, but a car drives
through it and it never fires.

This cache applies to ordinary activated scenery as well as pursuit breakers;
there is no separate six-second breaker respawn timer in these routines. Models
that remain resident still use their authored lifetime/sequence behavior. An
expired or pristine reloaded section restores its breaker map icons; global
`World_RestoreProps` restores all placements and icons and clears the cache.
The rewrite retains only hidden IDs and consumed-breaker metadata across tile
unload, never meshes, bodies, textures or child ownership. The original's finite
section-cache eviction policy and 2048-bit section limit remain separate limits.

## Restoring every prop

**[decomp + exe]** The global restore puts the whole world back: every scenery model restores its scene (placement,
parts, hidden state), every explosion in progress is killed, all pursuit breaker icons come back, the world's
animations are reset and the section cache above is cleared, so sections that are not loaded come back intact too.
While the play mode is racing it also releases the models whose exclude flags have bit 4 (props kept out of races).

It runs at two moments. **[lua]** The race graph fires the prop-reset event when it enters its intro state: once per
race entry, for a race engaged in the world, a chained next event and a quick race alike, and not on a restart.
**[exe]** The restart event runs the same restore itself, then removes the skid marks and flushes the traffic.
A third caller in the executable was not identified.

The rewrite restores at every race start, first or restart (`PropWorld::restore_all`, called from
`ready_race_start`): bodies back at their placements and asleep, models reset and shown, released parts and debris
removed, queued stimuli and explosion waves dropped, the record of unloaded sections cleared, all breaker icons
shown. Not modelled: the race-excluded props and the animation reset. Pursuit challenges do not restore
**[unconfirmed]** (their start in the original was not read).

All clocks and sinking movement advance on the shared 60 Hz world timeline.
Tests must cover visible/invisible transitions, exact expiry boundaries, resting
without dropout, sinking without ground reattachment, off-world exceptions,
parent release, placement restoration and identical traces across render rates.
Live original-game timing, static trigger recreation and occlusion remain open.
