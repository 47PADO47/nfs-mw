# Provenance: ambient traffic, budget, reach and stopping

For [traffic-race-driving.md](../specs/traffic-race-driving.md). Static reading of the installed PC executable (1.3, SHA-256
`80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`) and existing recordings of three races of the original, on
2026-12-16. Behaviour only; no code copied.

| Address | Role | Reading |
|---|---|---|
| `0x0041ebd0` | budget gate | all vehicle instances less the idle pool cars, below 20; opponents are not exempt |
| `0x00411820` | requested speed | capped by the present speed plus twice the step; no lower limit |
| `0x005ebbd2` | world move | calls the traffic flush in its releasing form |
| `0x005fef30`, `0x005fe840` | race roads | each leg is searched again with the shortcut that the found road uses closed, until a road uses none |
| `0x00788890`, `0x00765350` | shortcuts | a shortcut is the whole road nearest to its marker; its segments carry a flag of their own, which is not the race mark |

Recordings: one circuit and two runs of one sprint, one sample per vehicle per simulation step (position, velocity, requested
speed, pedals). 31 traffic cars were placed. One sprint run had a pursuit
from about 60 s on.

Rewrite: `ai/policy.rs` (budget), `ai/traffic.rs` (reach, speed), `ai/race_roads.rs` (race roads), `ai/instances.rs` and
`drive_input.rs` (world move).

### Entering traffic lanes

The PC traffic spawn eligibility query chooses on the heading-end profile. Checked the
immediate lane change and matched the two steps against the CC0 world navigator.
A recorded circuit placement on a road where the profiles differ was six metres from
the curve built with the departure lane. A separate junction placement is on the last
point of the approaching lane, with the collision-supported body 3.51 m above its spline.
The replay check measures the plan distance to a lane the production query can choose.
