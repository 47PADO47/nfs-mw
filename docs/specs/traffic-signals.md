# Traffic lights and indicators

An extension of the rewrite, not a reading of the original: its traffic never slows for a junction and never signals
([ai-traffic-world.md §1](ai-traffic-world.md#1-traffic-lights-and-stop-signs)). Every number here is a choice of the rewrite.

| Setting | Key | Default |
|---|---|---|
| Traffic Lights | `traffic_lights` | on |
| Indicators | `turn_signals` | off |

Both are in Extra options, Gameplay, Experimental, and in the F8 panel under World, Traffic.

## 1. What stays as it is

- **Both off.** `Ctx::lights` is `None` and the original driver decides everything. No shared random number is drawn
  differently and the state hash gets nothing extra.
- **A race, a chase or a scene** (`JunctionRules::free` is false). Nobody stops for a light and nobody chooses an exit early. A
  car that stood at a light when the chase began is driven off by the same control until it reaches about 6 m/s and then goes
  back to the original driver. Without that it would stand there for good: the original's stopped cars stay on the brake.
- **The amount of traffic** and where it appears. The rules of the manager are unchanged. A car held by a light does not count
  as idle; a car that a full junction holds at green does, so it is removed when nobody looks.
- Cops in a chase never look at the lights. Patrol cars behave like traffic.

## 2. The lights

Junctions, approaches and phases are in [ai-drivers.md](../ai-drivers.md#traffic-lights-a-rewrite-extension). The lamps are the
map's own signal heads ([ai-traffic-world.md §9](ai-traffic-world.md#9-signals-on-real-props)).

**Cars stop only for a light that can be seen.** A junction counts while at least one matched head on it stands and has power
(`Junctions::observe`). A junction without heads, or with all of them knocked over, is driven as in the original. The colour the
lamps show and the colour the cars obey come from the same clock. This makes the traffic depend on which scenery is loaded, so a
recorded run with the setting on repeats only with the same loading; with it off nothing changes.

## 3. The driver at a junction

Code: `scenes/world/ai/manners/`. The original driver still steers and still chooses roads. The manners take over the speed near
a junction and give it back afterwards.

- **The turn ahead.** The road cursor chooses its exit only when it reaches the junction. `RoadNav::turn_ahead` makes that choice
  up to 90 m earlier, with the same rules, from the car's own random numbers. One rule
  is added: a car in an outer lane draws again when it would turn left across the lane beside it.
- **The speed** is an acceleration, decided at the original's think rate. The lowest of these wins: the free speed of the road,
  a stop at the line, the car ahead on the route, and a junction that is not clear.
- **The stop line** is 3 m before the junction node, which lies at the near edge of the painted crossing. The front of the car stops 0.3 to 1.4 m before it.
- **Amber.** A driver stops when 3 to 4 m/s² is enough, and decides once. A red light stops everyone who can stop with 7 m/s²;
  a car that appears closer than that drives on.
- **The car ahead** is found on the route, also round the corner: 1.6 to 3 m behind a standing car, 1.0 to 1.6 s behind a moving
  one. In a queue the car stays in its lane instead of steering round the car ahead.
- **A fresh green.** In the first 6 s a car lets the cars of the other road leave the junction before it drives in.
- **A full junction.** At green a car waits at the line while something stands on its way through or just behind it.
- **A left turn** gives way. The driver goes when the car is out of the junction 0.7 s before an oncoming car can be there,
  reckoned from the way through, the speed of the turn and an oncoming car that speeds up. In the first 4 s of green it also waits
  for cars that still stand at the opposite line. Two left turns pass each other.
  A car that is past the line when somebody comes on waits inside the junction, short of the lane it crosses.
  When the light changes it no longer waits for cars that can still stop, so it is gone before the cross traffic starts.
- **The turn itself** is taken at a sideways 3 m/s², between 4 and 12 m/s, and the car has slowed down to that where the
  junction begins.
- **Patience.** A car that is held in the junction by something across its way creeps past after 6 to 10 s, or
  after 2 to 5 s once the light has changed, so two cars never wait
  for each other for good.
- **Differences.** Reaction time (0.35 to 1.2 s), acceleration, braking and gaps come from the car's entity id. Tractors are
  slower. The pedals are proportional, so the brake lamps are lit exactly while the car brakes or stands on the brake.

Not modelled: right turn on red, give-way rules at junctions without lights, pedestrian phases.

## 4. Indicators

- **When: a turn.** The car takes another road at a junction: a bend of more than 40 degrees, or of more than 15 when another way
  goes straighter. A road that closes to traffic still counts as another way; a corner without any other way is a bend of the
  road and is not signalled. The signal starts 2.6 to 3.6 s (each driver's own) before the junction, counted with the car's
  speed as it slows down, so it is nearer at low speed. A car that stands in the queue within 45 m of the junction signals from
  there. It ends when the car points along the new road.
- **When: a change of lane.** Only a lane that ends or that the car has to leave: the car comes in beside the start of its new lane
  and also moves across the road by more than 2.2 m, on a road of at most 130 m. It ends at 70% of the way over. A bend, a lane that
  drifts with its road and a road measured from another middle line are none (`RoadNav::lane_shift`).
- **People.** 3% of the turns are not signalled, 10% are signalled 1.2 s late. Nobody signals and then goes straight on.
- At least two flashes. After a crash that stops the car: both sides.
- **Rate.** 0.62 to 0.76 s per flash, half of it lit, each car on its own clock.
- **Where.** The models have no marker for them, so a car states its lenses (`nfsmw-data/src/car/indicators.rs`): boxes round the
  painted lens in `INDICATORS.TOML` beside the model, or in the built-in table for the game's own traffic
  ([car-lamps.md](../modding/car-lamps.md#indicators)). A traffic car that states none is searched
  (`car_lights/indicators/search.rs`): an amber patch of at least 20 cm² and at most 45 cm in the lamp art beside each head and tail
  lamp marker, or else the red of the tail lamp. A front without an amber lens gets no indicator: none is better than one in
  a wrong place. A broken lamp stays dark. A hitched trailer repeats its tractor.
- **How it looks.** The lens lights up in its own shape: the triangles of the car's surface in the box are cut into pieces of 13 mm
  and the paint decides point by point how much light comes through (`car_lights/indicators/lens.rs`). They are drawn additively
  just over the surface, so the body hides them as it hides the lens, with a small soft glow that grows after dark
  (`car_light_flares/indicators.rs`). Farther away, where the lens is less than 6 pixels, a dot takes over.
- **Colour.** Amber in front; amber or red at the rear, as the car had it. While an amber lamp is lit, the glow of the tail or brake lamp
  on that side drops to 15%, so the amber reads while the car brakes. A red one is the brake lamp itself: while that side
  signals its glow does not brake, only the lens flashes, and the other side shows the brakes.

The player's car and racers do not signal.

Known gaps:

- The game's own police cars are not in the built-in table and are not searched, so a patrol shows no indicators. A mod's police car does
  when it states its places.
- Some of the game's models have no lamp to light at a corner and stay dark there: the front of `TRAF4DSEDC`, the rear of
  `TRAFAMB`, `TRAFCEMTR`, `TRAFDMPTR` and `TRAFGARB`, all of `SEMI`, `TRAILERB` and `TRAILERCMT`.
- That an indicator goes out with its broken lamp is covered by a test of the lookup only, not by a crash in the game.

## 5. Checks

- `turn_ahead` and `signal` tests in `blackbox-roads`: the early choice is the turn the cursor then takes.
- `ai/manners` tests: stops, gaps, giving way and the flasher as pure functions.
- `turn_ahead` and `lane_shift` tests in `blackbox-roads`: a lone corner, a bend and a drifting lane are not signalled.
- `ai/signal_survey.rs`: 14 minutes of traffic at junctions all over the installed map, Rockport and Palmont. Every signal is held
  against what the car then did: at most one in twenty comes to nothing, and the typical one starts 2 to 4 s before the turn and
  ends within about a second of it. Ignored by default (it needs the installed game); it runs on the CPU.
- `traffic_steering::tests::lights`: a synthetic crossing with the real car simulation. A queue stops and leaves one by one, a
  chase releases it, and minutes of traffic from four sides pass without contact, without a red light run and without a jam.
