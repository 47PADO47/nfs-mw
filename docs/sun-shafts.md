# Sun shafts

In the native renderer, enable **Sun shafts** in F8 lighting and adjust **Sun shaft strength** (0-4, default 1). The
toggle is on in a new profile and off in an older one. Console equivalents are `set sun_shafts on` and `set sun_shaft_strength 1`. Nothing else needs
tuning: the effect follows the time of day and the weather.

The pass (`blackbox-gpu-passes`, `sun_shafts.rs`) marches each pixel of a half-resolution image through the sun's
shadow cascades and the cloud shadow map, up to 400 m or the end of the cascades. Air beyond the cascades, and all air
while sun shadows are off, counts for nothing, because its shade is unknown.

* **Sampling**: 28 steps, longer with distance. The pixels of each 4x4 block share out one step between them, and a
  depth-aware box that always holds one full block averages them again. The pattern is fixed, so it does not crawl. A
  depth-aware upsample adds the result to the scene before the upscaler.
* **Surrounding shade**: each pixel samples 16 points in a disk whose radius is one fifth of the image height. Each
  pixel of the 4x4 block rotates the pattern differently. The air texture keeps this estimate in alpha alongside the
  local ray. A 7x7 tent averages the rotations before the shade controls the brightness of the shaft. This keeps
  distant silhouettes from repeating inside a beam while preserving the sharp edges of the local ray.
* **Motion**: the shafts come mostly from air near the camera, whose shade changes completely between two frames at
  speed. Each view therefore blends the air over about 0.15 seconds. The shafts hang from the sun, so the history
  follows only the camera's rotation. It resets at a camera cut and where the scene distance changes.
* **Response**: shafts show where the sun breaks through shade. Each ray's light is scaled by the share of shaded air
  in its wide surroundings, so a gap in a canopy gives clear beams and an open view stays as it was. Fully lit rays that go
  far add less, because the sky and the fog already hold their light. The price: a wide gap
  seen from inside, along its length, looks like an open view and shows little of its own light. Shaded air also takes away a little of the
  scene behind it. The air thins with height above the camera.
* **Direction**: a Henyey-Greenstein term (g = 0.6) over a small constant part, brightest looking into the sun.
* **Conditions**: the surfaces' diffuse sunlight gives the colour, so a moonlit night shows only faint shafts. A low sun,
  mist, rain and short fog ranges thicken the air; a high sun leaves almost nothing. Overcast fades the shafts out.

The pass has its own GPU timer, `sun_shafts`.
