# World activity icons

Original retail PC 1.3 stores a table of world-icon types, model hashes and
particle-group hashes. The type numbers and world model/particle pair are
cross-checked against the GIcon interface in the CC0 reference and the names
in the user's installed InGameA and ATTRIBUTES files. See provenance.

Sprint, circuit, drag, knockout, tollbooth, speed trap and rival use their
matching CHECKPOINT_GEOMETRY_*_00 models and fxgame_icongrp_* groups. Safe
houses, car lots and custom shops use SAFEHOUSE/safe, CARLOT/lot and
CHOPSHOP/chop respectively. Hiding spots use HIDECAR/hidecar. Pursuit breaker
icons have no model in the table and use the pursuit particle group.

## Placement and visibility

Retail PC static inspection of `GZoneTrigger` construction, `RefreshZoneIcons`,
`UpdateTriggerAvailability`, `UpdatePursuit`, `UpdateIconVisibility`,
`GIcon::SnapToGround` and `GIcon::SetPosition` establishes these rules:

- Race icons use the engage trigger's Position and TargetActivity, not the
  race start grid. Place icons use their zone Position. Both receive zero
  rotation. Geometry and particles share that transform.
- Hiding icons use the HIDDEN track zone's stored position and elevation,
  not its polygon centroid, and also receive zero rotation.
- Ground snapping only applies to an authored zero elevation. Explicit
  elevations must survive, including on bridges and stacked roads.
- In free roam, event, shop and car-lot icons disappear during a pursuit.
  Safehouse icons remain available during cooldown. Hiding icons appear only
  during cooldown, not during the active chase or after escape.
- Place-zone `BinIndex` (field 0x6CE23062) is an unlock threshold: the current
  bin must be no greater than that positive threshold. It is not an icon index.
- Race icons follow career event availability. Unsupported race categories do
  not produce a replacement icon. Model and particle assets are independently
  optional.
- Boss races use the rival model and `fxgame_icongrp_rivalr` group rather than
  the underlying circuit/sprint icon. The retail table's type 7 emitter hash
  matches this installed group.

- An armed, incomplete career speed camera in free roam uses type 13:
  CHECKPOINT_GEOMETRY_SHORT_ORANGE_00 with fxgame_icongrp_speedt. Its world
  position comes from the installed gameplay camera record. This marker is
  independent of road-entry availability and uses the same distance admission
  and transform for geometry and particles. The installed stock shared pack
  does not contain this model. The particle group still renders. The marker
  disappears after completion.

These are static PC findings, not a matched original-game frame comparison.
Both camera types use the emitter group range below. Other entries use 250 m.
Exact section-spawn ordering
and original global icon-pool limits are not established. Race/cutscene hiding
remains the world scene's lifecycle policy. Synthetic datasets without engage
triggers retain grid-based entries for compatibility; installed engage records
take precedence whenever present.

## Marker band

Read from the installed `InGameA.bun` models and global textures. Each
`CHECKPOINT_GEOMETRY_*_00` model is a short octagonal band: an outer and an
inner wall (4.2 to 6.0 m outer radius, the inner wall 0.6 to 0.9 m inside it)
from 0.2 to 1.8 m above the icon position, 96 vertices in one shading group.
All vertices of a model share one colour. The alpha is zero at the top and
bottom rows and peaks in the middle row at 1.0 m: 63/255 for most types, 89
for drag, 101 for safe houses, 114 for knockout and 127 for hiding spots. The
colour, not the texture, gives each type its hue (for example the custom shop's
amber 240, 192, 0 and the safe house's green 45, 111, 0).

The single texture is `OBJ_CHECKPOINT_SCROLL`: a 64x128 greyscale smoke
column, alpha usage modulated, `AlphaBlendType` 2 (additive), two-sided,
alpha sorted, repeating in both directions. Its UVs repeat once per octagon
side on the outer wall, with V running from 0 at the top to 1 at the bottom.
It scrolls in smooth mode (`world-texture-scroll.md`): about 0.94 octagon
sides per second around the band, so a bright streak circles it in roughly
8.5 seconds while the smoke drifts slowly upwards. The band is thus an
additive, vertex-faded, scrolling glow, not a lit surface.

### Enhanced rings

An optional F8 effect ("Enhanced event rings", `enhanced_event_rings`, off by
default, blackbox renderer only) replaces the band with a glowing shell of
the same colour, relative strength, outer radius and top height. The shell is
traced analytically against the finished scene depth and added to the image.
It is brightest just above the ground and fades to nothing at the top. Seen
edge on it gathers more light, so its outline reads as a volume, and it
fades softly where it meets the road or other geometry. A thin glow line on
the ground marks the outer wall. A slow drifting pattern circles the ring,
standing in for the scrolling texture. Rings fade out over the last 30% of
the 250 m admission distance. The icon models' placement, trigger and
particle groups are unchanged.

## Race cameras

A running speed-trap race uses the race camera type (14). Its world model and particle
group match type 13. Position it at the course sphere in render space within the
emitter group's FarClip distance (1000 m on PC, ordinary activity range as fallback).
Admit the marker early enough to let the half-Hz camera emitter start and fade in. Only the player's still unscored slots appear. A scored slot retires
its minimap and world icon, independently of the score or career state of other racers.
The minimap has a separate eight-item SPEED_TRAP_RACE_CAM pool. Distant targets remain
on the rim, including during police attention. Do not mix it with the event entrance or
the free-roam cameras. The running race uses the full set of targets for the world and
the eight nearest remaining cameras in the road plane for the minimap. On a speed-trap race,
no generic gate dot covers the next orange camera symbol.
