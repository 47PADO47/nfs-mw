# Ground contact integration

- Source executable hash and reference revision are recorded in
  [the specification](../specs/ground-contact-response.md), written before implementation.
- Seven synthetic inputs were executed through the original PC single-plane
  response: centred, sliding, off-centre, tilted, elastic, stationary and separating.
- Source regressions compare original synthetic velocities, angular velocities,
  normal impulse and friction state. Ground queries additionally exercise deep
  penetration, per-surface friction and disabled-ground integration.
- Cloud support, car contacts and cargo remain on the shared fixed clock;
  full-state render-rate regressions are run after integration.
- 2026-12-25: the points a car meets the ground with, and the face each point is held against, were read in the PC
  executable and the CC0 reference named in the specification, and compared with a running game: the contacts of a
  stock hatchback and a stock coupe that fell from three metres and that drove over a kerb into a wall. The points were
  the car's own cloud, unscaled, and the kerb gave no body contact.
- Props and bodies without prepared terrain still take ground height and normal from collision rays.
