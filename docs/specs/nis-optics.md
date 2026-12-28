# Scene camera effects

[Provenance and limits](../provenance/nis-optics.md). These are camera properties of a scene. They end with that
camera. They are separate from shake on a car channel, road vibration in a chase view and motion blur at speed.

## Track

**[PC and data]** The interval that supplies the eye and lens also supplies the following channels. Interpolate
the endpoint pairs with zero slopes at both ends. Each interval starts anew, including at a cut.

| Offset | Field |
| --- | --- |
| 0x0C | 32-bit shake clip name hash, zero for procedural shake |
| 0x5C | two near plane distances, metres |
| 0x64 | two shake amplitudes |
| 0x6C | two shake rates |
| 0x74 | two subject distances, metres |
| 0x7C | two aperture indices, one byte each |
| 0x7E | two letterbox percentages, one byte each |
| 0x80 | two time percentages, one byte each |

**[data]** 719 keys across 84 nonempty NIS tracks. Of these, 540 keys in 57 sets have a focus interval,
310 keys in 38 sets have shake, 199 lower simulation speed. Only BL04 and BL06 use the bars, up to 12.5%
of screen height at each edge. One FMV camera set also has focus data. Neither replay nor marker camera
packs use focus. This does not imply a rendered effect on every platform or an effect on decoded movies.

## Focus

**[PC]** Index below zero or at least 37 disables focus. Round to the nearest integer and limit to 0 through
36. The f-number is two raised to that integer divided by six. Use the actual whole FOV in 16-bit turns.
The lens length in mm is 15.96 divided by the tangent of the integer half-angle. With lens length L,
subject distance S in mm (at least 10), and f-number N, the focus limits follow the thin-lens equations.

- H = L² / (0.03 N) + L
- Near = (H − L) S / (H + S − 2 L)
- Far = (H − L) S / (H − S) when the denominator exceeds 0.00001 mm, otherwise 100,000 metres.
- Convert to metres. If far falls below near, use near plus 0.01 m. The PC stores midpoint and full width.

The PC renderer sets its maximum depth-of-field setting to zero. A computed camera interval alone does
not mean an image was blurred. **[ours]** The native renderer may use this interval as an enhancement
during in-engine scenes. F8, Effects, Scene depth of field controls it. Enabled by default for players, it is forced off under stock rules.
Reconstruct axial distance from the reverse depth and the near plane of this camera. The dormant PC
parameters imply a linear ramp to full blur over 20 interval widths on either side of the sharp interval.
The sampling pattern, peak radius and edge rejection are host choices. Use the current frame alone and
read depth in normalized screen coordinates even when depth and colour resolutions differ. Apply to scene
colour before UI and captions. No pass outside an enabled shot. The host samples a 16-point spiral
disc with radius up to 1/180 of the image height. Taps from the opposite side of the sharp interval
are excluded and taps approaching focus lose weight. The mirror keeps its own projection and stays sharp.

## Other screen effects

See [scene events](nis-events-3.md) for time of day, weather, overlay messages and motion blur. An explicit
motion blur disable must also suppress blur contributed by the pursuit look. The camera's near distance
changes the projection. A missing or invalid distance keeps the normal camera near plane.

## Continuous camera motion

**[PC]** Only a continuous join shares a velocity. Use the existing shot continuity test (including
eye and look coordinates, spaces, kind, lens, roll and tangent scale). For an interval lasting A with
chord P, next to one lasting B with chord Q, use the average of P/A and Q/B weighted by B and A
respectively. Multiply by A and the current endpoint tangent scale to get the Hermite tangent. This
applies to the eye, look, lens and roll. A linear segment remains linear and still supplies a chord
to its cubic neighbour. An isolated endpoint uses only its own chord. Zero kind has no tangents.

**[PC]** In camera axes right, down, forward, compose the shake after the base view.

- For a named clip, look up the name hash in the shake table (0x3B211). Names start at byte 15 in
  the record header. Each entry has six floats. Take the integer part of scene seconds times 30
  times the current frequency, wrapping at the clip length. Multiply all six values by amplitude.
  The first three are the vector part of a quaternion whose scalar part is the square root of
  one minus the vector length. The other three translate the view. **[ours]** Normalize the
  rotation to keep a rigid camera frame. The PC game holds each entry for a thirtieth of a second, two even frames at
  60 a second. At other rates that is a still camera and then a jump, so run a Catmull-Rom curve through the looping
  entries: they are reached at the same times and at the same strength. A missing named clip gives no shake.
- With no name, generate two independent angular displacements. The arguments are seconds times
  frequency times 1.618 and 1.382. Add six octaves of linearly interpolated value noise, doubling
  the argument and halving the weight at each octave. Use the same signed value at each integer.
  For integer i, mix x = i XOR (i shifted left by 13), then evaluate 15731 x³ + 789221 x + 3523796237
  modulo 2³¹. Subtract the result divided by 2³⁰ from one. Amplitude scales the sum in degrees.
  Quantize to signed binary angles and scale their sine by sin(half FOV) / sin(30 degrees), then
  take arcsine. Rotate about camera X then Y. A frozen scene retains its pose.

## Field of view

**[PC]** Convert the two lens endpoints to whole horizontal binary angles before interpolation.
Compute atan of the smaller-to-larger ratio of sensor half-width and lens length, taking the complement
when the lens is shorter. Quantize the ratio to 16 fractional bits. Interpolate between adjacent samples
of atan at multiples of 1/256, rounded to the nearest binary angle. Truncate the interpolated half-angle
before doubling. The FOV tangent is 100 times the angle change at one hundredth of the lens tangent.
The resulting cubic or linear FOV is truncated to whole units.

## Panel cues

**[installed]** The black fade package also has temporary black and white pulses. In the package's
960 Hz timebase, FLASH is black with alpha knots (0,0), (120,255), (180,255), (480,0).
WHITE_FLASH has the same alpha and white colour. FADE_FROM_WHITE_3SEC is white fading from 255 at
0 to 0 at **3600** ticks, despite its name. The new cue replaces the prior script on this panel.
Never carry a temporary peak into the next scene as a completed black fade. A message to another
package does not stop this panel's timer. Match package names as authored, without inventing a
recipient for unrecognized or padded names.
