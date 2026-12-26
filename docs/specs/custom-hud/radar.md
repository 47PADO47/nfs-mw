# Custom HUD: the police detector

The Custom look of the original's radar detector: what it finds, its range and cone, and its rhythm are the game's own
([../hud-pursuit-state.md](../hud-pursuit-state.md), "Radar target and sweep"). Slot `PoliceRadar` (12), `custom/radar.rs`.

## 1. The picture

A small fan of upright lights at the top centre, 94 by 34 units at scale 1. It covers what the detector sees: 45 degrees to
each side of straight ahead.

| Part | What it says |
|---|---|
| where the lights start | the side the cop is on; that light is the longest and stays the brightest |
| the lights | they run from there to both ends of the fan once a cycle, faster the nearer the cop is: 1.5 s at 300 m; the whole fan is lit for the last tenth |
| their colour | a cop: the police's blue from 125 m on, the danger colour within 65 m, a mix between them. A speed camera: the accent, at any distance |
| the arrowhead | points at the target, and flashes at the start of a cycle, which is when the detector clicks |
| the camera's sign | over a small arrowhead, only for a speed camera, so its kind does not hang on a colour alone |
| the dark band behind the lights | a slim arc with a soft shadow (`art::FAN`) that keeps them readable on a bright sky; there is no plate |

The share of the lights that is lit is the Remastered detector's `reveal`, over the binding's own cycle (`HudBinding::radar_beat`),
so the lights keep step with the click. The detector has no sound of its own in this look.

## 2. When

| Moment | Picture |
|---|---|
| driving, no cop in the cone or in range | the fan is dark and at 60 percent, without the arrowhead; the original keeps its unlit lights on the screen too |
| driving or cool-down, a cop found | as above; also in a race, whose police it finds |
| driving in free roam or in a speed trap race, a speed camera nearer than any cop | as above, with the camera's sign |
| in a chase | gone, as in the original |
| the countdown, a drag strip, a world without police | gone |
| the escape or busted card, the card of a takedown | gone while the card is up |
| the card of a speed camera ([feedback.md](feedback.md) section 2) | it stays, with the mirror and without it: both have room |
| the Speedbreaker | fades with the rest of the HUD, the mirror as well, as in the original |

It fades over `fade_out`. With motion reduction the arrowhead does not grow at the click. It does not depend on the map's
mode.

## 3. Its place

- The race's calls and a mod's stand under it (`radar::taken`); in a chase they move back up.
- With the rear-view mirror on there is no fan: the detector is built into the mirror, as the original's is (section 4).
- The ring round the minimap no longer shows a cop ahead: one place says it, and it is there without the map as well.

## 4. The rear-view mirror

`custom/mirror.rs`. The slot draws the mirror in the look's own frame: a glass of 178 by 45 units at scale 1 with round
corners, in a rim 2.5 units thick with a fine light line, its shadow, and a shade the rim throws on the glass. It hangs 7
units under the window's top edge at every scale, in the middle of the content box, so it takes the top eighth of the
picture and nothing is pushed over the road.

- **The picture** is the one Original shows (`app/mirror.rs`); a theme names it with the texture `MIRROR_PICTURE`, which the
  presenter maps to it. The capture takes the glass's shape from the drawn quads, so it is not stretched.
- **When** it shows and how it fades follow the original's mirror in the HUD package (`mirror_frame_opacity`): the same
  setting, the same 0.6 s fade-in, gone where the package hides it.
- **Solid:** the HUD's opacity does not apply to it. A mirror one can see through shows two roads at once.
- **The detector** is a row of the same 23 lights along the lower edge, left to right the same bearings as the fan, with the
  arrowhead under the light at the target. The row stands on a dark strip with round corners that comes
  out from behind the glass, so its lights stay readable on a blue sky. A camera's sign stands there with a small arrowhead at its outer side.
- **The calls** stand under the row, or right under the mirror in a chase. The countdown, the end of a chase and the cards
  keep the place they have without the mirror.

What the detector finds is fair to show ([fair-knowledge.md](fair-knowledge.md)): it is a device in the car, which gives a
direction and a distance, not a place on the map.

Pictures: the `detector` scenario goes through nothing found, a cop far off, one at the side, one close by and a speed camera; `speed-trap` has the cameras of a race.
