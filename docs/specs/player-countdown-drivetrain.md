# Countdown drivetrain comparison

This supplements [player launch](player-launch.md) and the
[driving status](../player-driving-status.md). PC v1.3 remains the execution
reference. Xbox source can identify shared rules but does not establish PC
floating-point behavior. The game still loads the user's PC installation.

## Clutch play while engaging

In first or reverse gear, the negative net-torque clutch-play adjustment applies
in every clutch state. When road torque is less than engine torque and their sum
is negative, sample the clutch-play curve at `1000 * sum`, multiply its result by
the sum and the configured clutch slip, and add that to road torque. Do not gate
this operation on the clutch being fully engaged.

The later positive-throttle road-torque relaxation is a separate operation. It
requires an engaged clutch, first/reverse gear, positive throttle and opposing
road/engine torque. Splitting these gates preserves ordinary engaged behavior
while correcting the engaging case. No clutch constants or grip values change.

The remembered transmission-minus-engine RPM difference belongs only to the
engaging state. Engaged and disengaged branches clear it to zero; engaging
records the current difference after checking for a large sign reversal. A
difference remembered before the clutch opens must not halve the stiffness of
a later engagement. Neutral bypasses these gear-coupling branches.

## Displayed RPM with an open clutch

The displayed-RPM decay uses the faster limit in neutral, or above first gear
when either a gear change is active or the clutch is fully disengaged. An open
clutch must keep the faster decay after the shift timer expires. Engaging alone
does not select that limit. First and reverse retain the ordinary decay limit,
including while staged. Apply the existing smoothing blend after that limit.

This corrects higher-gear RPM presentation. It does not establish the cause of
the reported first-gear countdown rev behavior or change clutch engagement.

## Evidence and acceptance

The selected PC binary's control flow independently confirms the distinct gates;
see [provenance](../provenance/player-countdown-drivetrain.md). The existing
original Golf captures begin in first gear with a disengaged clutch and include
clutch engagement during countdown. They also distinguish actual engine RPM from
displayed RPM, which may remain elevated after lifting the throttle.

This correction is not complete countdown acceptance. Independent per-call tire
replay cannot establish engine/clutch state sequencing. One-step engine replay
must preserve the previous engine and transmission speeds, clutch state/timer,
attributes, actual wheel feedback, controls and call order. Sequence replay must
initialize once and preserve subsequent engine state. Missing wheel feedback
must be reported as missing or diagnostic, never silently treated as exact.

## Stationary engine movement

At a standing start the primary car has an extra visual roll around its
forward axis. The body's physical pitch and suspension travel are separate.
Keep the wheel and brake matrices, collision transform and camera independent
of the roll. Apply it to body parts and their lights. An intro's scripted
body movement owns its own frames.

Read the base model's engine rev angle, speed, response and three vibration
parameters from ecar. Normalize the displayed RPM from idle to maximum RPM.
Normalize current horsepower between idle power and the maximum power across
the torque samples with full induction. Current power uses the smoothed RPM,
engine torque at that speed, throttle and induction.

Ignore changes in normalized power below 0.005. Ramp positive power change
per second times EngineRev across 0 to 0.2. The maximum kick is EngineRevAngle
times the current power and RPM shares. Approach the requested kick at most
EngineRevSpeed degrees per second, keeping the result within the current
maximum. Add a sine at EngineVibrationFreq Hz with amplitude in degrees
equal to RPM share times (EngineVibrationMin plus EngineVibrationMax times
RPM share). The clock wraps every ten seconds.

Sample this motion in simulation time and interpolate for display. In this
implementation it starts with the standing grid, continues into the race and
resets whenever the grid is cancelled, the race ends or the car is replaced.
A stationary car with no gas stays quiet at idle. Leave rolling starts alone.
