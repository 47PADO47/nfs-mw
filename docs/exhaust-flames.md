# Exhaust flames

Flames at the car's tail pipes while nitrous burns, for a moment after a gear change on an upgraded engine,
and as a short backfire each time the engine sound's sputter pops after you lift off the throttle.
Everything is read from your own install at run time (the pipe markers of the car, its particle group and the
flame textures); nothing of the game is stored in this repository. How the original does it, and what the
rewrite decided for itself, is in the [spec](specs/exhaust-flames.md).

Engaged nitrous also draws the PC taillight smear: 24 extra sets of the installed
brake flares over three historical car poses. It retains normal brake brightness
and centre-lamp state, stops immediately on release or depletion, and is independent
of Exhaust Flames and experimental Speed Trails. History uses the shared 60 Hz
simulation clock for consistent length across display rates; the stock PC history
advances per rendered view. See the [nitrous presentation spec](specs/nitrous-light-trails.md)
for the original algorithm, timing choice and remaining visual-parity limits.

## Switching it on and off

**Options > Video > Exhaust Flames: On / Off**, in the main menu and in the pause menu. It is **on by
default**: a car at rest pays one check per physics step, and a flame is at most 4 pipes x 2 emitters x 96
particles. Turned **off**, nothing of it exists: the pipe markers, the particle definitions and the textures are
not read, no particle or vertex buffer is built and the physics step skips it. Turning it on while driving loads
it at the next frame; turning it off frees it. Menu changes save when you leave Options; the other ways last for
the run, or are saved in the config file.

```toml
exhaust_flames = true
```

CLI: `nfsmw play --exhaust-flames` or `--no-exhaust-flames`. Environment: `NFSMW_EXHAUST_FLAMES=off`.
F12 console: `set exhaust_flames off` (also `exhaust_flames off`, and `set exhaust_flames` flips it).
The usual order applies: command line, then environment, then the config file, then the default.

On the native renderer the flames are drawn as volumetric gas by default ([enhanced exhaust](enhanced-exhaust.md));
**Enhanced Exhaust: Off** shows the sprites described here.

The existing blue nitrous tint from main is retained: it swaps red and blue
of each particle. This is a host approximation, not a measured original-game colour.

The burning nitrous is drawn **smaller than the group's data** (`exhaust/scale.rs`): sprites at 30 % of the width and
leaving the pipe at 8 % of the speed, so the glow ends well under a metre from the pipe instead of filling the view behind the
car. The 2012 game's nitrous is a small glow in each pipe, 0.3 m wide growing to 0.7 m at its brightest
([chameleon-nitrous.md](formats/chameleon-nitrous.md)); the 2005 group (a 0.45 m fire and a glow growing to 1.5 m, thrown out at
16 m/s) is far bigger. The two factors are the rewrite's own, set by eye; the blow-off and the backfire keep the group's numbers.
The "NFS Most Wanted 2012" nitrous variant keeps its glow to 0.7 m, the width its effect file gives at the peak of the alpha.

## When it flames

| Trigger | What you see | Needs |
|---|---|---|
| Engaged nitrous | The car's installed NOS particle group at full intensity until release or depletion | nitrous actually burning; holding the key with an empty tank does nothing |
| Gear change (up or down) above 10 m/s | The full flame for 0.06 to 0.3 s (the car's own pitch time) | an upgraded engine, or a car whose engine cannot be upgraded |
| A sputter pop with the throttle released | A half-strength flame for 0.06 s per pop | the sound running (not `--no-sound`) |

The engine upgrade level follows the installed garage performance package; `exhaust-flames engine 1`
can override it for diagnostics. Nitrous and backfire do not depend on that level. The backfire follows
the pops the sample layer's sputter module plays
([engine sound](specs/engine-sound-aems.md)): about five over a couple of seconds after a lift-off at high
revs, none at a steady throttle. A car a mod added (the converted 2012 cars) has no sample layer and so no sputter module:
the backfire and the pops its own sound logic decides at a lift-off (`audio/car/own_sfx/logic.rs`: a backfire at 3 to 25 % of
the lift-offs by revs, one to three pops after it, now and then a lone pop) report the same pop notices, each when its sound
plays, with or without a recording for it. A mod car with a `[car_sound.overrun]` table ([car-sound.md](modding/car-sound.md#the-overrun-backfire-car_soundoverrun)) decides its bangs by a charge instead: a strong bang, the pops after it and a burning flame light the pipes, a weak bang does not. A pop with the pedal down is not shown on the game's own cars. The original draws no
flame for the sputters; this link is the rewrite's own. Cars with no pipe markers (some cop and service vehicles) show
nothing.

## Cars a mod added (the converted 2012 cars)

They flamed hardly at all, for three reasons, and the host now treats them apart (`exhaust/trigger.rs` `MOD_*`, `step.rs`,
`load.rs`); the game's own cars are unchanged:

- **No shift flame.** A mod car has no `ecar` record, so it takes the class-wide `default` one, which has the `NOSEffect` group
  but no `ShiftSpeed` / `ShiftAngle`; a shift event with no timing is dropped at once (section above). It now falls back on the
  racers' timing (8 and 2.25, a flame of 0.28 s at full strength) when its record has none, and its engine level counts as
  one that allows the blow-off. It flames at every **up-shift made under power** (throttle at least 0.35, above 10 m/s); a
  down-shift or an up-shift off the pedal has none (the lift-off has its pops).
- **A pop flame of 0.06 s at half strength** is four physics steps, easy to miss in a capture and not enough for the denser
  emitters. A mod car's pop now flames for 0.15 s at full strength, for **every** pop its sound reports, whatever the pedal does
  by the time the bang is due (the bangs are delayed 0.12 s or more after the lift).
- **A variant's pop effect hid the game's flame.** `replace_pop` (the "NFS Most Wanted 2012" nitrous variant) hides the game's
  orange flame, but the variant's pop effect plays with the pedal up only, so a shift flame under power vanished. The game's
  flame is now hidden only while the pedal is up. The default Original variant has no replacement and always shows the flames.

Not the cause: the nitrous shrink (`scale.rs`) changes the blue lanes only; the orange lanes keep the group's numbers (a fire
of 0.35 to 0.45 m thrown at 6 m/s for 0.075 s, and the glow). The size and speed of these flames are the stock cars'; the
pipes are the car's own nitrous locators (`mods/nfsmw-2012-content/src/pipes.rs`). The pop chance of the sound logic (3 to 25 %
of the lift-offs by revs) is unchanged: the flames follow the pops that play. Only the sound and the pop gain decide how often.

## Bikes (the RIDE 6 mod)

A bike is a mod car, so it flames at its pops like one (every pop its sound reports, a flick at full strength, an up-shift made
under power), with three differences (`exhaust/trigger.rs` `BIKE_*`, `scale.rs` `compact_bike`, `load.rs` `shift_timing`, `step.rs`).
Cars are unchanged.

- **Where.** At the markers `LEFT_EXHAUST`, `RIGHT_EXHAUST` or `EXHAUST` of the bike's body solid, one for each silencer, which
  the importer writes at the silencer's outlet ([ride6-bikes.md](modding/ride6-bikes.md#the-exhaust-flames)). A bike with two
  silencers flames at both; a bike whose files have no marker shows no flame. **With an aftermarket exhaust fitted** (the shop's exhaust
  slot) the pipes are the fitted silencer's own outlet(s), written in the binding of its part (`markers`), and the body's stock
  ones are not used: the flames, the pops and the shift flicks start where the fitted exhaust ends, a twin at both cans
  ([modding/ride6-bike-upgrades.md](modding/ride6-bike-upgrades.md#what-the-importer-writes)). An exhaust with no recorded outlet (a bike
  imported before) keeps the stock pipes. The flames are reloaded when the garage changes the model (`replace_model`).
- **How big.** The group's orange emitters at 0.4 of their size (`BIKE_FLAME_SCALE`): the sprites, the speed they leave the pipe at, the
  accelerations that bend them and the volume they start from. The enhanced exhaust draws its burst at 0.4 as well (a car's pop
  burst is 0.28 m long and 0.14 m wide, a bike's about 0.11 and 0.06 m). The factor is a choice: a motorcycle's outlet is far
  smaller than a car's tail pipe and its pop is a short flick; there is no data for a bike's flame.
- **When else.** A **down-shift with the pedal up** (above 10 m/s) flicks the pipes, like the blip of a rider changing down; a
  down-shift under power does not. The flick lasts 0.125 s (`BIKE_SHIFT_TIMING`: 8 degrees per second over 1 degree) against 0.28 s
  of a car's blow-off. A bike has no nitrous, so there is no blue flame.
- **The backfire is the shift flame, repeated and a quarter bigger.** Each pop the sound plays (a bang and its one to three pops, or the
  pops of a lift-off) is one flick of the same emitters, texture and 0.125 s as the shift flame, at `BIKE_BACKFIRE_SCALE_OVER_SHIFT` = 1.25
  of its size (0.5 of the group's emitters against 0.4), once per pop and in step with it, instead of one long flame that every pop
  restarted. A plain lift-off draws nothing of its own: only the pops the sound rolls light the pipes. Details, the choices and the
  tests: [specs/ride6-bike-flames.md](specs/ride6-bike-flames.md).

## Console

`exhaust-flames` (or `exhaust-flames status`) prints the pipes, the engine level, the live particles against
the budget and whether it is flaming; `exhaust-flames engine <n>` sets the engine upgrade level;
`exhaust-flames pop` fakes one sputter pop (a backfire whatever the throttle is).

## Budgets

At most 4 pipes and 96 live particles per pipe emitter (the group needs about 40 fire and 25 glow
particles), so at most 768 sprites (4,608 vertices) per frame. Emitter storage is reserved when the
car loads; stepping does not allocate; emitters with nothing alive and nothing to spawn are not stepped; the
vertex buffers go back to the flames after each upload and the renderer reuses its GPU buffers. Flames are
drawn depth-tested without writing depth, like the other world effects. The fire's alpha is multiplied by 4 (spec 8.5): its data value is too faint to see. These are resource bounds, not
measured speed-ups.

## Reproducible checks

```sh
D="3:brake=1;1.5:throttle=1,steer=0.5;0.5:throttle=1,steer=0.12"   # back out of the bus bay, pull away
nfsmw view-world --drive --drive-script "$D;0.05:pop" --screenshot pop.png
```

A scripted screenshot run has no sound, so the `pop` key of the script stands for a sputter pop; the blow-off needs a gear change above 10 m/s.
To see a converted car's shift flame (offscreen, muted; the `up` key shifts up at the start of its segment, under power):

```sh
nfsmw view-world --drive POR911CARR12 --drive-script "3:throttle=1;0.1:throttle=1,up;1:throttle=1"   --screenshot shift.png --screenshot-count 12 --screenshot-interval 0.05 --screenshot-delay 3 --muted
```
 The log prints
`exhaust flames ...` once a second of a scripted run. Unit tests cover the shift timer, the backfire gate,
the budgets, the setting's layers, the console and the menu rows; the real-install tests read the pipes,
the group and the textures of every car (`cargo test --release -p nfsmw-data -- --ignored`) and check the
option screens. The look of the flame against the original game is unverified.
