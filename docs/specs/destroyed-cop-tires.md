# Destroyed police chassis and tires

## Chassis controls

The driver and the suspension consume different controls **[verified]**.
The driver can release the pedals or ask for a quarter brake during retirement.
When the chassis sees the destroyed flag it substitutes zero gas, full service
brake and full handbrake. Apply this after driver input shaping and before
wheel forces, even during shock and below 2.5 m/s. Do not copy the substitution
back into the driver's requests or mark an engine as blown to obtain it.

Pursuit cars, patrols and standing roadblock cars use the
[Simple suspension](cop-simple-chassis.md), including in a spike layout. Keep
that tire model after a wreck. All loaded wheels receive service braking.
The rear pair also receives the handbrake and uses the locked tire response.
The driver's zero throttle prevents powered slip. Keep the existing support
timer, contact gates and wake behavior in [wreck motion](wreck-motion.md).
The substitution does not directly stop the body, suppress an impulse or erase
its spin. It is separate from the sleep policy for parked cars.

## Isolated no-handbrake reference

The following scalar reference covers a loaded tire without handbrake input.
The rear wheels of a destroyed police car do not meet that condition.

Ordinary brakes act directly on all wheels, with authored brake
torque scaled by 10 rather than the racer scale 4. Engine braking is split equally
between supported tires of each authored axle; racer differential/traction assists
are bypassed. Loaded tires retain rolling angular velocity and zero longitudinal
slip. Lateral grip ramps with the quantized absolute slip angle to 12 degrees,
times grip boost, 1.54, load, authored grip scale and traction boost. Combined
forces are capped at load times static grip times traction boost times
(1 + 2.5 times brake). Corner drag uses absolute forward speed above 1 m/s and
coefficient 0.5; below that, lateral force scales by min(abs lateral speed, 1).
Surface drive/lateral multipliers apply only to unbraked rear tires. Ordinary
brakes never invoke racer wheel-lock/history or friction-ellipse integration.

The previous no-powered-slip, no-handbrake model is a separate scalar test
case. It cannot establish full-car stopping distance, high-speed tumbling
or response to a second obstacle.
