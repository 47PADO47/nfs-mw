# Custom HUD police detector

The Custom HUD draws the detector and rear-view mirror in slot `PoliceRadar` (12).
The [shared detector](../hud-pursuit-state.md#radar-target-and-sweep) supplies the target, bearing, distance,
light reveal and clicks. The Custom HUD has no timer or sound of its own.

## 1. Reading the detector

A faint arc stays at the top centre while the road ahead is clear. On contact a narrow arrow points along the
bearing, up to 45 degrees either side of straight ahead. Each mark has a narrow dark edge to keep it legible
against the sky. The rows stay symmetrical as the arrow turns.

- Police use short blue blocks. The lower row ends one block earlier on each side. The lights sweep from the
  centre towards both ends with the package's LED reveal. The sweep repeats faster as the car approaches.
- A speed camera has two steady, unbroken lines on each side in the HUD accent, amber by default.
- In both cases the rows grow wider and brighter at 200 m and again at 65 m. The upper row spans four,
  six or eight lamp positions on each side. Within 65 m the blocks also grow thicker and stay partly lit
  between sweeps.

The patterns and widths distinguish the targets and distances in every palette. Reduced motion keeps the rows
fully lit. High contrast darkens the edges and brightens the idle arc.

## 2. Visibility

Free roam, races and pursuit cooldown use the same display. The detector clears its target during an active
pursuit and fades away, leaving the mirror in place. It also makes room for countdowns, takedowns and pursuit
end cards, and stays hidden on drag strips and in a world without police. The speed camera score card can
appear while the detector is tracking the next camera.

## 3. Placement and mirror

At HUD scale 1 the detector reserves 22 units at the top of the safe area. The lit span grows from about 142
to 232 pixels at 1080p, keeping the arrow centred as the rows fill. The same instrument sits just
below the glass when the mirror is on. The whole arrangement stays centred on ultrawide windows.
Race calls clear the detector, or just the mirror during a chase.

The mirror uses the game's rear view (`MIRROR_PICTURE`) and follows the original mirror frame's visibility and
fade. The glass is 178 by 45 units at scale 1 with round corners, a thin rim and a shadow. It hangs 7 canvas
units below the window edge. HUD opacity leaves the glass solid so the forward view cannot show through it.

The `detector` scenario cycles through idle, three police bearings and a camera. `cop-nears` shows the changing
sweep. `speed-trap` shows the camera signal alongside a race score card.
