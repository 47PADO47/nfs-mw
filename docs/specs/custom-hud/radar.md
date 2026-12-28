# Custom HUD: the police detector

The Custom look of the original's radar detector: what it finds, its range and cone, and its rhythm are the game's own
([../hud-pursuit-state.md](../hud-pursuit-state.md), "Radar target and sweep"). Slot `PoliceRadar` (12), `custom/radar.rs`.

## 1. The picture

A car's parking sensor turned forward, 62 by 47 units at scale 1 at the top centre: the mark of the player's car at the foot,
and leaning lights over it on up to four arcs. It covers what the detector sees: 45 degrees to each side of straight
ahead. A cop behind the car is not in the original's signal, so it is not shown here either.

| Part | What it says |
|---|---|
| where the lights stand | the side the cop is on; they slide with it |
| how many arcs there are | how near it is: one, and one more towards the car at 200 m, 125 m and 65 m. An arc lands with a small jump (0.22 s). Of the outer arc the rest is there faintly, so one lit piece far from the car does not look lost; the others are not drawn without light |
| hot: all four arcs, their lights close together and at their brightest, in the danger colour with most of its grey taken out | within 65 m. Before that they are the police's blue, thinner and dimmer, so the colour is not the only sign |
| a light that runs down the arcs to the car | each click of the detector: every 1.5 s at 300 m, faster the nearer the cop is. It is white, and a warm light on hot arcs: white on red is pink |
| the camera's sign in the place of the car's mark, and the accent | a speed camera; it never turns to danger |
| the narrow dark band the lights of an arc stand on | keeps them readable on a bright sky; it moves with them, and there is no plate |

The run of the light starts with the binding's own cycle (`HudBinding::radar_beat`), so it keeps step with the click. The
detector has no sound of its own in this look.

## 2. When

| Moment | Picture |
|---|---|
| driving, no cop in the cone or in range | hardly there: the car's mark at 42 percent and the outer arc at 16; the original keeps its unlit lights on the screen too |
| driving or cool-down, a cop found | as above; also in a race, whose police it finds |
| driving in free roam or in a speed trap race, a speed camera nearer than any cop | as above, with the camera's sign |
| in a chase | gone, as in the original |
| the countdown, a drag strip, a world without police | gone |
| the escape or busted card, the card of a takedown | gone while the card is up |
| the card of a speed camera ([feedback.md](feedback.md) section 2) | it stays, with the mirror and without it: both have room |
| the Speedbreaker | fades with the rest of the HUD, the mirror as well, as in the original |

It fades over `fade_out`. With motion reduction an arc is in its place at once. It does not depend on the map's
mode.

## 3. Its place

- The race's calls and a mod's stand under it (`radar::taken`); in a chase they move back up.
- With the rear-view mirror on there are no arcs: the detector is built into the mirror, as the original's is (section 4).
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
- **The detector** is a row of 23 lights along the lower edge, left to right the same bearings, with an arrowhead under the
  light at the target. A nearer cop has more of them: 4, 8, 13 and 19 degrees to each side of it, with the steps of the arcs. The row stands on a dark strip with round corners that comes
  out from behind the glass, so its lights stay readable on a blue sky. A camera's sign stands there with a small arrowhead at its outer side.
- **The calls** stand under the row, or right under the mirror in a chase. The countdown, the end of a chase and the cards
  keep the place they have without the mirror.

What the detector finds is fair to show ([fair-knowledge.md](fair-knowledge.md)): it is a device in the car, which gives a
direction and a distance, not a place on the map.

Pictures: the `detector` scenario goes through nothing found, a cop far off, one at the side, one close by and a speed camera; `speed-trap` has the cameras of a race.
