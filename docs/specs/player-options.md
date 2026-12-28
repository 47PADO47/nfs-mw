# Player options routing

## Evidence and behavior

The original option categories contain Player between Gameplay and Controls in
both the front end and pause menu. Selecting it opens the shared option-row
package with the Player category, rather than a separate camera screen. Its
controls are Transmission, Camera, Gauges, Race Information, Split Time, Score
and Leaderboard, in that order.

The main-menu Player header uses language label `0xC055165F`; the pause header
uses `0xD9DC2F12`. Installed English strings read `player` and `PLAYER`.
The Camera row uses installed language label `0xF6CCDC5F`, `Camera`.
Player retains its existing icon texture and category label. Its menu item must
be enabled, selectable and reachable from both category strips. Leaving the
screen saves changed settings and returns to the category strip with Player
still selected, using the normal package animations and input handling.

The remake also offers camera shake, widening at speed and speed units after Camera. Original puts
Free Roam Map Mode and Race Map Mode at the end of Player. Custom moves those map settings, Race Information and
the leaderboard to its [HUD page](custom-hud/menus.md#4-the-hud-options-page). Both styles keep Camera
on Player, including in the pause menu. Remastered retains the additional Camera row on Gameplay.

Which of these settings a career keeps for itself is in [career-player-options](career-player-options.md).

## The original's switches

`[player_options]` in the config file, or in the career's own file. All are on by default, as in the original.

| Row | Key | Off |
|---|---|---|
| Gauges | `gauges` | No speedometer, tachometer, gear, nitrous, turbo and speedbreaker meter; in a drag race no shift lights, engine heat and shift calls either, but the speedometer stays **[exe]**. |
| Race Information | `race_information` | No place, clock and lap or progress, and in a drag race no speedometer **[exe]**. |
| Split Time | `split_time`: `on`, `lap_record`, `best_lap`, `last_lap`, `off` | No [split line](split-time.md). |
| Score | `score` | No total bounty and no cost to state, in the Original HUD **[exe]** and in the Custom one, which leaves the points out of its race strip as well. |
| Leaderboard | `leaderboard` | No leaderboard. |
| Car Damage (Gameplay page, before Rearview Mirror) | `car_damage` | No car shows dents, broken glass or broken lamps, and hits add none. Sparks, sounds, crash physics and the cars' health stay. Turned on again, the damage a car had shows again. |

Two rows of the Audio page are general settings: Interactive Music (`interactive_music`; off, the songs go on in a pursuit)
and EA Trax (`radio`).

The switches work in every HUD theme. The Show HUD row of the Gameplay page (`hud`) hides the whole HUD; the original
has no such row. In a split-screen race the switches count for both players' HUDs. The original keeps them per player.

Evidence: [provenance](../provenance/player-options-switches.md).

Single-player routing does not expose inactive player-selection triggers.

## Validation

Synthetic checks assert the Player control order and unique category ownership.
Installed-package regressions navigate to Player through both category strips,
check the installed header and row strings, change Camera with left/right,
verify the existing settings partial, leave through Back, and verify save and
return selection.
