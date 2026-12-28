# Ambient traffic: who counts, when it goes, what it notices and how it stops

Four rules of ordinary road traffic that decide how a race feels: the vehicle budget, the move to another place, the cars a
driver takes notice of, and a stopped car. They complete [ai-traffic-spawning.md](ai-traffic-spawning.md) and
[ai-traffic.md](ai-traffic.md); the roads of a race are in [traffic-race-population.md](traffic-race-population.md).
Evidence: [provenance](../provenance/traffic-race-driving.md). For the tag meanings, see
[evidence tags](../README.md#evidence-tags).

## 1. Opponents take places in the budget **[PC binary]**

The traffic manager makes no car while 20 vehicles are active. The player, the opponents, the police and the traffic all
count. A race of four leaves at most 16 places, and the shares of the car types are worked out without the others.

**Rewrite.** The same at the original's budget of 20 with the native population. Any other budget, a custom fill and a custom
replenishment are the player's own number of traffic cars: opponents do not cut it **[ours]**. The police's own budget still
leaves the opponents out **[ours]**.

## 2. What a driver takes notice of **[PC binary]**

Each car has a reach: the larger of the radius it asks for and twice its speed. Two cars notice each other when the squares
of their reaches, centred on the cars, overlap. So a racer at 60 m/s is noticed from 120 m plus the traffic car's own reach,
although the traffic car alone looks 10 to 30 m ahead. Whether a noticed car matters is decided by the trail, as before
([ai-traffic-obstacles.md](ai-traffic-obstacles.md), [traffic-queue-parity.md](traffic-queue-parity.md)).

**Rewrite.** The same test, for traffic and for a searching patrol, which drives by the same action. The original refreshes the
list every fourth step; the rewrite does it at each use **[ours]**.

## 3. A stopped car stays stopped **[PC binary, PC runtime]**

The speed a traffic car asks for is never above its present speed plus twice the decision step. Its pedals hold the brake
below 0.5 m/s. A car that braked to a full stop therefore asks for about 0.33 m/s, holds the brake and stays where it is,
also when the road ahead is free again. It leaves the world by the normal removal rule.

In three recorded races 8 of 31 traffic cars came to a stop without being hit, and none of them drove off again.

**Rewrite.** The same. The earlier floor of 1 m/s, which made stopped cars drive off, is gone. Only the optional traffic
lights extension keeps it, so that a queue leaves on green **[ours]**.

## 4. A move to another place takes the traffic **[PC binary]**

When the player is put in another place of the world all traffic is released and the type timers get a new random head start.

**Rewrite.** A placement in free roam more than 150 m from the car's last position counts as such a move **[ours]**. A shorter
one, such as a reset onto the road, leaves the traffic. With guests in a shared world nothing goes **[ours]**.

## 5. Checks

- Without game data: the tests named `traffic_race_population`, `traffic_parity`, `a_stopped_car_stays_stopped_on_a_free_road`
  and `only_a_placement_in_another_place_is_a_world_move`.
- `installed_traffic_race_replay_of_a_recorded_field` (needs the game and a recorded field) drives a recorded field of cars
  through the live manager for several seeds and writes every traffic car's path.
- `installed_traffic_race_replay_accepts_the_recorded_placements` checks that the road rules accept the places where the
  original put cars.

The replay has no collisions between traffic and the recorded cars, and no police. It says nothing about crashes, or about
density during a pursuit.

### Arrival lane of a new car

**[exe]** On an eligible two-ended segment, query the profile at the node the car is
heading towards, accounting for inversion and direction. Pick a forward traffic lane.
The initial immediate lane change uses that lane's offset at *both* endpoints. A lane
index alone is ambiguous when the two profiles have different numbers of zones. The
next segment still joins the end of the current lane to its own destination lane.

### Replaying placement observations

The first logged body is already in its chosen traffic lane. Test whether a legal, forward
spawn lane on the race route reproduces that body, including a lane ending at a junction.
Running the nearest-road query on the body a second time can select a connector rather
than its approach. **[ours]** For a 60 Hz recording allow 0.75 m in plan, 4 m in height
(the road spline can run below the physical road and the log tracks the body centre), and require a horizontal direction dot
product of at least 0.95. Do not remove the production ban on spawning in a connector.
