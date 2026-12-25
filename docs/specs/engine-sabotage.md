# Engine sabotage

How an engine that a race script sabotages breaks down. The prologue race `16.2.1` uses it
([story-flow.md](story-flow.md) section 2.4). Record: [../provenance/engine-sabotage.md](../provenance/engine-sabotage.md).

## Rules

1. `SabotageEngine(car, seconds)` starts a countdown. It does nothing to the throttle, the clutch or the nitrous.
2. While the countdown runs, each engine step multiplies the engine speed by `1 + 0.5 * sin(24 * pi * left)`, where
   `left` is the time left in seconds. The engine note and the rev counter swing twelve times a second and the car
   surges and drags with them. The swing is applied before the engine speed is limited.
3. At the end of the countdown the engine blows: no throttle and no nitrous, the car rolls to a stop on its own drag, and
   the race script hears `notifyengineblown`.
4. Sabotaging an engine that is already failing changes nothing. **[ours]**
5. A reset of the car, or the end of the race, repairs the engine. **[ours]**

## Check

In the original the car runs at 53.7 m/s when the engine is sabotaged and the race ends 6 s later
(5 s of countdown, 1 s in the script).
