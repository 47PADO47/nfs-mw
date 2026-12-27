# Exhaust flames

- **Spec:** [exhaust-flames](../specs/exhaust-flames.md).
- **Sources read for the spec:** dbalatoni13/nfsmw (decompiled, CC0-1.0), under `src/Speed/Indep/Src`:
  `World/CarRenderConn.cpp`, `World/VehicleRenderConn.cpp` and `.h`, `World/CarRender.cpp`, `World/Car.hpp`,
  `Ecstasy/EmitterSystem.cpp` and `.h`, `Physics/Behaviors/DrawCar.cpp`, `Physics/Behaviors/EngineRacer.cpp`,
  `Physics/PhysicsUpgrades.hpp`, `Generated/AttribSys/Classes/{ecar,emitterdata,emittergroup,pvehicle}.h`,
  `Generated/AttribSys/Classes/emittergroup_hash.h`. The installed game's own data (`attributes.bin`, the car
  solids, the particle texture pack) was read with the repository's readers to fill in the values.
- **Implemented:** 2026-10-09, from the spec only (decompiled code not open while writing the Rust).
  On 2026-10-17 the missing engaged-nitrous telemetry was connected to the existing
  NOS emitter group, following spec section 2. Nitrous overrides transient triggers
  at intensity 1, independently of engine upgrades; release stops births and lets
  existing particles expire. Synthetic tests cover sustained burn, release,
  disable and parked effects. Final-pixel parity remains unverified.
- **Checked against the game by:** unit tests of the trigger, the shift timer, the spawn and update rules; real-install
  tests of the data (groups, markers, textures); a rendered capture of the flame. No side-by-side capture of the
  original game was available, so colours, size and the look of the flame are unverified against it.
- **PC shift events.** Two stock runs of 15.2.1 recorded 30 renderer shift events, all on the player.
  The second also measured gears in the render packets. All 12 forward changes on the player had a shift
  event. Three opponents made eight upshifts and one downshift in submitted frames within 30 m, above 10 m/s,
  with the engine flag set and nitrous off. None sent a shift event or fired the shift effect. The nitrous
  effect ran separately. This checks the trigger, not how bright a flame looks.
- **Known differences from the original:**
  - The curve basis `hermite_basis` and the platform particle blend state are inferred (see the spec).
  - The lift-off backfire (a short flame at each sputter pop while off the throttle), the `exhaust_flames`
    setting, the 4x alpha gain of the additive particles, the particle budgets and the loading only while the setting is on are the rewrite's own design
    (spec section 8); the original ties no visual to the sputters.
  - The installed engine upgrade level follows the garage performance package.
    The console can still override it for effect diagnostics; changing the
    package replaces that override. Junkman modifiers alone do not change the
    ordinary engine level used by the existing trigger spec.
  - Enhanced and mod-car effects can still turn computer opponents' gear changes into flames.
  - The miss-shift smoke (drag races), distance culling and the global particle caps are
    not reproduced; the emitter library omits start delays and on/off cycles (unused by these effects).

No game asset is stored in the repository: the particle definitions, the pipe markers and the textures are read
from the install at run time.
