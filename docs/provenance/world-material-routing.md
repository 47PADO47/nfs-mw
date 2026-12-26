# World material routing

- **Spec:** [Original PC world material routing](../specs/world-material-routing.md).
- **Sources read for the spec:** retail PC 1.3 `speed.exe` shader descriptor,
  constructor/resource loader and embedded WORLD, TREE, WORLDNOFOG and
  WORLDPRELIT effects (proprietary; private disassembly, no code copied).
  [noclip.website MW renderer](https://github.com/magcius/noclip.website/tree/master/src/NeedForSpeedMostWanted)
  (MIT; read-only corroboration of family/vertex-format distinctions).
- **Date:** 2026-10-15. Specification precedes implementation.
- **Checked against the game by:** executable SHA-256 identity, bounded descriptor
  table and constructor/resource-loader inspection, D3DX shader disassembly,
  byte-exact comparison of all 31 embedded effects in stock and preferred modded
  executables. These are static observations, not a captured gameplay draw.
- **Known differences:** original projected shadow maps, reflective ID 1 and
  glossy-window ID 5 materials, runtime sampling/culling state and gameplay
  matching remain incomplete. Normal family 3 and native sky composition have
  separate specifications and independent original shader fixtures. The custom
  lighting/shadow enhancements remain independent.

The stock executable SHA-256 is
`80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`;
the preferred modded executable is
`bde12bdd158b7f861078ad4527f5a656f34c6068e4a2120f28044f92f0fa158c`.
Their embedded shader resources match even though the complete executables differ.
The original shader descriptor table and constructor establish indices rather
than relying on an assumed order of resource names.

## Camera direction marker

The PC direction marker's installed solid has a single effect-0 group and three
authored vertex brightnesses. Read the PC GPS draw, view submission, per-object
transform and world colour setup against the same executable as above. The view
submits an ordinary model with no light rig. The World setup transforms the
time-of-day sun into local coordinates and normalizes it. Ambient and diffuse
come from the world's lighting block. The marker uses the World arithmetic
above. The remake omits additional scenery light sources for this camera object.
The effect dispatch and lighting inputs are static evidence. Equivalent final
colour grading between the two renderers has not been established.
