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
| their colour | the police's blue from 125 m on, the danger colour within 65 m, a mix between them |
| the arrowhead | points at the cop, and flashes at the start of a cycle, which is when the detector clicks |
| the dark band behind the lights | a slim arc with a soft shadow (`art::FAN`) that keeps them readable on a bright sky; there is no plate |

The share of the lights that is lit is the Remastered detector's `reveal`, over the binding's own cycle (`HudBinding::radar_beat`),
so the lights keep step with the click. The detector has no sound of its own in this look.

## 2. When

| Moment | Picture |
|---|---|
| driving, no cop in the cone or in range | the fan is dark and at 60 percent, without the arrowhead; the original keeps its unlit lights on the screen too |
| driving or cool-down, a cop found | as above |
| in a chase | gone, as in the original |
| the countdown, a drag strip, a world without police | gone |
| the escape or busted card, the card of a takedown | gone while the card is up: with the mirror on, both would have the same place |
| the Speedbreaker | fades with the rest of the HUD, the mirror's frame as well, as in the original |

It fades over `fade_out`. With motion reduction the arrowhead does not grow at the click. It does not depend on the map's
mode.

## 3. Its place

- The race's calls and a mod's stand under it (`radar::taken`); in a chase they move back up.
- With the rear-view mirror on, the slot draws the mirror's frame from the HUD package, and the fan stands under the frame.
  Original has the detector in the frame.
- The ring round the minimap no longer shows a cop ahead: one place says it, and it is there without the map as well.

What the detector finds is fair to show ([fair-knowledge.md](fair-knowledge.md)): it is a device in the car, which gives a
direction and a distance, not a place on the map.

Pictures: the `detector` scenario goes through nothing found, a cop far off, one at the side and one close by.
