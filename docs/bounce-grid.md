# RT global illumination in Performance mode

Choose **Performance** under **RT global illumination** in the graphics menu or F8.
Performance is faster than [Quality](bounce-light.md) but gives softer light with less shade
and color in trees. Changing the setting takes effect immediately in a session with ray tracing.

Performance replaces the per-pixel trace, history and four blurs with a single-bounce irradiance
field. It keeps the existing material and lamp evaluation, authored ambient correction, half-resolution
sampling and surface-aware resolve. It does not feed indirect light back into the next sweep.

* Three rolling grids cover the camera at spacings of 1, 3 and 9 metres. Each has 24 × 24 × 12
  world-fixed addresses. A stationary view refreshes one height in every column per frame.
  At 64 directions per probe, that is 110,592 primary rays before any sun visibility tests.
  The field adds 3,649,552 bytes. Off and Quality release it.
* A probe stores incident light convolved against six cardinal cosines. The squared normal components
  blend the three facing lobes. Eight directional distance moment pairs estimate the visibility of the
  shaded point. The lookup weights the eight neighbors by distance within the cell, facing and visibility.
  It fades between levels and toward authored lighting beyond the outer grid. Nearby leaf coverage
  reduces the skylight estimate in dense foliage.
* Sampling directions stay fixed. A change to a lamp, occluder or streamed tile can take twelve frames
  to reach the entire grid. World addresses and ages reject old cells. Moving across a grid boundary
  fills newly exposed cells immediately. Camera cuts, teleports and screenshots refresh the entire
  field. During streaming, incomplete geometry cannot overwrite valid light. Points without valid
  neighbors use the authored ambient light. Thin walls can still leak light.

The visibility method follows the ideas in [Majercik et al., 2019](https://jcgt.org/published/0008/02/01/).
The moving multiscale arrangement draws on [Majercik et al., 2021](https://jcgt.org/published/0010/02/01/).
The compact representation and scheduling here are an independent implementation.
