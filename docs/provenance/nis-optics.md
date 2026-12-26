# PC scene lens and screen effects

Observations from the installed PC Black Edition camera packs, the retail PC executable and camera parameter
samples in the opening scene. No original program, shader, camera records or frames are included.

- Camera mover 00482EC0, camera parameters at 0xB4, 0xB8 and 0xBC. 0046D5E0 converts FOV to lens length.
  0046D680 adds 0.5 before converting the aperture index to an integer. The table doubles every six steps.
  The measured near distance over 920 scene samples agreed with the zero-slope interpolation to within
  0.00002 m. With the measured FOV, 916 of 920 focus midpoints agreed within 0.1 m. Very long far distances
  amplify differences in tangent precision. This is a camera parameter check only.
- 006D2100 sets the renderer limit to zero, 006C1990 clears the setting and 006C1780 caps it at the
  supported limit. The setting, limit and active flag all stayed zero across 907 opening-scene samples,
  including 712 with nonzero focus. 006E7220 gates the effect and supplies dormant constants. For distance units of 1024 m,
  the slope is 1024 divided by 20 times the width, with offsets of negative far and positive near divided
  by 20 times the width. The embedded PC effects did not expose a matching blur kernel. The host kernel
  is an enhancement. No claim of identical output on another platform.
- Installed camera sets, including unused alternatives, were counted independently of scene activity
  and event execution. The CARP event lists have 24 blur-off and two blur-on entries, 47 overlay
  messages, one two-second screen flash and ten photo-finish entries. Event entries need not fire.

- 00482160 prepares endpoints. 0047F490 blends velocities according to interval lengths when
  00477EE0 and 0046D0A0 find a continuous join. Fitting the opening eye to a cubic after undoing
  shake gave an end tangent of approximately (−27.02, 106.05, −45.23) for the first key.
  The duration-weighted calculation gives (−27.03, 106.03, −45.23).
- 00482EC0, 00478290, 00469330 and 004699D0 select the recorded movement. On the first 155
  measured views the median position residual using the joined curves fell from 31.5 to 2.7 mm
  when also applying the named translation. 00467420, 00467350, 00467290 and 004673C0 provide
  the two-axis procedural alternative. The measured rotations from 27.35 to 28.81 s in the
  opening scene follow the predicted angle and sign to within about one binary angle step per axis.

- 00482160 prepares separate FOV coefficients. 0046D620 evaluates angular slopes, 0045DED0 maps ratios
  to angles, 0046DEE0 evaluates the curve. A mathematical atan grid generated from the spacing and
  rounding rule agreed at all 257 samples. On 920 opening camera samples the computed FOV agreed
  exactly 918 times, within one 16-bit turn unit twice. Interpolating lens before conversion instead
  differed by up to 47 units on the same recorded times.

- The compressed in-game pack decodes to the same bytes as its uncompressed sibling in this install.
  In its BLACK_FADE_OUT.fng package, message responses map FLASH, WHITE_FLASH and FADE_FROM_WHITE_3SEC
  to like-named scripts. Their colour keys supply the durations and alpha values. These names occur
  in the third, sixth and thirteenth rival scene bundles. The separate FLASHERS package has no camera
  key requesting it in the installed scene tracks. Padded message destinations need runtime evidence.
