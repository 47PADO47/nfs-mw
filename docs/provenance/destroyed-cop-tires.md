# Destroyed police coasting tires provenance

PC executable SHA256 80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c:
Ghidra identity confirmed before bounded inspection of Simple Tire::UpdateLoaded
at 0x69f020. The no-powered-slip/no-handbrake branch confirms the angle ramp,
brake-dependent force limit, rolling wheel velocity, low-speed brake law, absolute
forward-speed corner drag and rear-only unbraked surface gates. An isolated,
hash-checked x86 execution matrix supplies independent numeric outputs covering
forward/reverse, sideways motion, low speed, ordinary brake, engine braking and
non-unit surfaces. Inputs use 4000 N load, 0.35 m radius, grip/static/dynamic
1/1.2/1.1, grip boost 1.2, traction boost 1 and corner drag 0.5. These are synthetic
routine inputs, not captured full-car trajectories or guessed installed masses.

The CC0 reconstruction SuspensionSimple.cpp corroborates the control/drive split
and declares regular brake scale 10. The existing racer adapter uses scale 4;
the generic policy receives their ratio from the game adapter. No original binary
bytes, tables or installed assets are included. Selected modified executable
SHA256 bde12bdd158b7f861078ad4527f5a656f34c6068e4a2120f28044f92f0fa158c
is a different full file; any matching mapped ranges establish static identity
only. No live injected mod behavior is asserted.

The saved PC task wrapper at 0x6b2870 lacks a function definition. Its rear
overshoot grip correction is not claimed as PC-verified or implemented here.
See the contract for remaining Simple physics gaps.

Offline PE mapping found the loaded routine's 1741-byte range, the angle wrapper's
127-byte range and the three referenced brake/lateral gain constants byte-identical
between those two files. This does not extend to arbitrary executable ranges.

The matrix includes explicit brake-dependent saturation at brake 0.1: lateral
-5991.7788 N and longitudinal 2675.2664 N after corner drag, traction 0.81057614.

## Destroyed state overrides the chassis pedals

PC 1.3, same image as above. Read the common chassis state calculation
(0x69D4D0) and compared with Chassis and SuspensionSimple in the CC0 reference.
The destroyed branch writes gas, brake and handbrake before the tire task.
The driver retirement action is upstream and does not determine the final
brake inputs. The earlier isolated tire observation remains valid for its
given zero handbrake input.

In three staged free-roam runs the chassis returned zero gas, full brake and
full handbrake in all 410 sampled destroyed states. Two runs used a breaker
message and a straight rolling release, one a disabling side impact. In two
more runs the ordinary and spike roadblocks had four and three stationary
cars respectively. All seven used the same Simple suspension caller as the
moving pursuit unit. The live standing inputs were zero gas, full brake
and no handbrake. After the breaker all seven gained full handbrake.

The same installed civic released on pavement at 1.5, 5 and 12 m/s after
destruction came to rest in the original within one second in three controlled
runs. These releases probe low-speed braking independently of the shape
and angle of a prior car collision.

In the paired remake releases, the forward displacement six seconds later
fell from 10.22, 14.47 and 16.35 m to 0.02, 0.32 and 1.72 m. Original
displacements were -0.01, 0.24 and 1.52 m. Speeds first dropped below
0.001 m/s on updates 11, 31 and 40 in both runs of the comparison. The
support histories before release were not identical. Later wall bounces,
travel and rotation after a disabling side impact still differ.
