# Drag race chassis and engine rules

Every car in a drag race, driven by a person or by the computer, uses these rules from placement until the race ends.
Other races keep the ordinary rules in [vehicle-steering-assists-aero.md](vehicle-steering-assists-aero.md) and the
tire spec. See [provenance](../provenance/drag-chassis.md).

| Rule | Ordinary | Drag race |
|---|---|---|
| Lateral grip scale | speed curve times 1.2 | 3.0 at every speed |
| Traction scale, forward gears and neutral | speed curve times 1.1 | 1.1 at every speed |
| Traction scale, reverse | 2.0 | 2.0 |
| Downforce scale | catch-up scale, 1.0 or more | the larger of that scale and 1.5 |
| Rear stability gain | tire curve over speed | 0.1 at every speed |
| Tire yaw torque, full chassis | car value | car value times 1.6 |
| Tire yaw torque, simple chassis | car value | unchanged |
| Burnout state | first gear at full throttle | always reset |
| Drift state | ordinary transitions | always reset |

The perfect-launch traction gain is added after the fixed traction scale. Staging still multiplies the traction boost.
The slip limit is unchanged. Aerodynamic drag is unchanged.

The rear stability gain, burnout and drift belong to the full chassis. The simple chassis has none of them.

## Engine of a computer driver

A computer driver has the same event engine as a person. The rev limiter works at the red line only while the car
stages; after release the engine can turn to the top of its curve, and torque above the red line follows that curve.
Reverse gear is refused. The gearbox shifts automatically by its ordinary points. A computer driver earns no perfect
shift, and its engine has no heat and does not blow. The rules for a person are in [race-mode.md](race-mode.md#8-drag-races).

## Owner

`blackbox-vehicle` takes the values as `StraightLineConfig` and knows no game constants. The scene supplies them in
`drive/sim/race_launch.rs`: for a person with the race launch rules, for a computer racer each step from its drag flag.
