# Career opponent performance and adaptive difficulty

Evidence is in [the PC measurement notes](../provenance/career-racer-matching.md).
This applies to human-led career races. A custom race continues to use its difficulty selector.

## Building the grid

A model or preset selects the opponent's appearance. For an AI racer the vehicle factory
requests the full ordinary performance target for all three axes, also when the character
uses an installed preset. The match happens after the initial customization has been read.
Keep the player's career build, split-screen cars and network seats out of this step. If an
added car cannot supply ordinary upgrade data, keep its own usable build.

The physical car can be much stronger than the driver is allowed to demand. See
[driver skill](ai-driver-speed-skill.md) sections 2 and 4. In a career race, calculate
one weight per axis from the player's normalized rating and the character's minimum.
Below the minimum, blend from the weaker car's value toward the opponent's value
by the fraction of the remaining rating range needed to reach the minimum. At or
above the minimum the weight is zero. Use the top-speed weight for maximum speed,
handling for both grip values, and acceleration for the drive curve and nitrous boost.
The quick-race weight is zero. The car's actual hardware stays fitted.

For characters with no car assigned, the PC takes a pool whose stock ratings do not
exceed the best human rating plus 0.2 on any axis, capped at 1. Its maximum ratings
must be nonnegative and its vehicle must have the opponent eligibility flag. It
shuffles the eligible models with one full-range swap per element, takes at most
three and cycles them in grid order. The remake keeps a seeded stream independent
of traffic, filters to installed models and retains the old fallback pool when no
compatible candidate is available. Authored overrides still consume their slot.

## Skill and catch-up

Read the signed career bonus from the profile, divide by 32767 and clamp to [-1, 1].
The default is zero. For character skill s between 0 and 1, use

- positive bonus, weight 0.5 + 0.5 s
- negative bonus, weight 0.5 - 0.25 s

Add bonus times weight to s and clamp to [0, 1]. Use the same signed bonus in
[the career catch-up tables](ai-racers-catchup.md). The profile value and the
per-racer signed adjustment during this race are distinct. A career race with one
person uses catch-up irrespective of the quick-race switch.

## Updating the saved bonus

The first decisive result of a normal single-player career race can change the bonus
once. Ignore races without an opponent, a positive length or a post-race screen.
Ignore multiplayer and events with no result. A ramp is linear from zero to one
between its endpoints and held there outside them. Clamp the updated bonus to
[-1, 1], multiply by 32767 and truncate toward zero for the profile word.

- If the player wins, measure the nearest still-racing rival's distance to go.
  Add up to 0.4 using the ramp from 200 to 750 metres. No remaining rival
  progress means no adjustment.
- When a rival finishes first, measure the player's remaining distance. Subtract
  (0.1 plus 0.3 times the ramp from 0 to 300 metres) times the fraction the
  player completed. For a knockout loss use the remaining distance within the lap.
- A restart during a race, a blown engine or a destroyed player car can reduce the
  bonus when the player is behind. Subtract up to 0.4 times player completion,
  using the same 0 to 300 metre ramp on the gap to the leader.
- For a speed-trap race, wait for the results. Compare the player's positive
  points to the best rival's positive points, dividing the difference by the higher
  total. A winning margin of 5 to 20 percent adds up to 0.2. A deficit of 0 to
  20 percent subtracts up to 0.2.

The remake uses the available race progress and route length. Exact progress
interpolation and the time at which unfinished speed-trap scores settle remain
comparison limits.
