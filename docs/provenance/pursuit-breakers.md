# Scenery sequences and pursuit breakers

### Vehicle admission to placed props

PC 1.3 static trigger construction (0x667e70 and 0x7701d0), the full rigid-body query (0x781840,
0x7669f0) and matrix reconstruction (0x6200f0) establish the activation box in
[prop attributes](../specs/prop-attributes.md). The placed trigger flags omit the tilt bit.
The CC0 world trigger manager also describes the projected vehicle box.
In an isolated control, omit the construction supports from the avoidance list but keep physical
contacts enabled. A wagon drove through the bend at street speed. The fallen barrel's trigger was
tested and never admitted it. No breaker fired. The control establishes contact eligibility only.

The PC scenery callback (0x6772c0) and damage callback (0x6a85b0) both gate on the length of the
same three-component incoming normal velocity before dispatch. See the measured callback fields
in [cop contact provenance](cop-destruction-contacts.md). In a controlled tractor run the tipped
barrel activated and touched other objects. The first sampled normal speeds were below 1 m/s,
with no scaffold event. Activation and impact signalling are separate.

- **Spec:** [pursuit breakers](../specs/pursuit-breakers.md); format
  [model hierarchies](../formats/model-hierarchies.md).
- **Sources:** installed PC 1.3 event packages, attribute collections, collision
  and render hierarchies; the CC0 dbalatoni13/nfsmw event headers, generated
  hashes and WorldModel rendering; private executable inspection. The original
  executable SHA-256 and reference revision are recorded in the world-sequencer
  format/provenance documents. No original code, assets or event bytecode is included.
- **Measured behavior:** detachment emits WORLD_DETACHED (`0x697050`);
  ESpawnFragment resolves named children and respects visibility/spawn flags
  (`0x63B320`); physics-model initialization starts the attribute sequencer
  (`0x677830`, `0x6E9F20`); explosion callbacks send EXPLOSION and optionally
  EXPLOSION_DAMAGE, applying force when outward point velocity is below the
  expansion speed (`0x677100`). ESpawnExplosion uses three independent target
  bits: smackables, non-player vehicles and players (`0x63B120`). Positive
  IncludePlayers therefore survives ExcludeVehicles. Area messages carry the
  emitting model position (`0x62FB90`). Stop-cop messages retain an expiring
  spherical area (`0x62AF90`, `0x439E60`). The cop manager's task applies the zones before it updates patrols and
  pursuits, and a police vehicle inside one is destroyed (CC0 reconstruction of the manager's task and of the damage
  behaviour's destroy routine; the same behaviour is written in `ai-pursuit-roadblocks.md` section 7). The perpetrator
  hiding latch and the pursuit's hidden-zone time are in [pursuit hiding](../specs/pursuit-hiding.md).
- **Implementation:** 2026-10-11, from the specification. Named scenery models,
  area stimuli, timed fragments, ownership, hide/kill/wake effects, expansion
  waves and cop braking run on the shared clock. Vehicle and scenery fragment
  budgets are separate. Missing art/bounds cannot hide an intact parent.
- **Installed verification:** all hierarchy records parse. Real car contacts
  trigger the installed tire-shop support (six surviving pieces and a hidden
  roof), beach scaffold (four pieces), and gas pump (31 surviving pieces through
  the support/roof chain). Each emits a stop-cop area. Their complete body,
  force, state, visibility and stop-event traces agree across 5, 15, 30, 60,
  120, 144 and 240 FPS and uneven frame durations. Parent tile unload removes
  every child and grid entry. CPU checks verify installed solids without
  fabricating GPU handles; rendered gameplay still needs comparison.
- **Pursuit chain, 2026-10-20:** the breaker events `EBreakerStopCops` and `EPlayRaceNIS` ("Moment") are read from
  every action and tag list of all 75 installed engines (16 open a zone; none carries `EPursuitBreaker`). An installed
  census places the breakers by streaming section. An installed world test streams the city around a gas station,
  hits a pump, sees the roof open its 16 m, 5 s zone and checks that the patrol car inside is wrecked and counted
  while one far away is not. This is a CPU-level check of the chain; it is not a live-play comparison.
- **Map icons, 2026-11-06:** the icon source is `GManager::RefreshTrackMarkerIcons` (`0x5F19D0`): it frees the kind-12
  icons and calls a callback (`0x5EBE70`) for every track position marker whose name hash is that of `IconMarker`, which
  allocates a kind-12 icon at the marker's position (`AllocIcon` `0x5E9EC0`). Kind 12 is `GIcon::kType_PursuitBreaker`
  in the CC0 reconstruction's `GIcon.h`. Section spawning is `SpawnSectionIcons` (`0x5EDEF0`). An installed test lists
  the 37 `IconMarker` records and checks one per gas station (`nfsmw-data` `installed_breaker_icons_are_the_icon_markers`).
- **Limits:** first-contact IMPACT_1 is a trigger adapter; the full PC collision
  stimulus levels and original static-trigger lifecycle are not reproduced.
  Simple-physics requests use the full body solver. No-physics pieces do not
  collide. Global allocation competition with vehicle/static models is not
  modeled. Explosion broad phase uses body spheres and applies force at the
  body centre; original shell selection, point placement, damage, causality,
  occlusion and cinematic slowdown are unverified. Named joints in scenery
  fragment events are skipped. Model kill currently restores a placement at
  release. Cinematics, authored particle/audio effects, dynamic regions,
  pursuit score notifications beyond the wreck count, the cinematic moment, the helicopter in a zone and the
  breaker music/speech remain open.
