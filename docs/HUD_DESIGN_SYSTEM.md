# HUD design system: Rockport after dark

The visual source of truth for the **Custom** UI style (`ui_style = custom`): the driving HUD, the maps, the menus and
the results. It states the look and the rules; the behaviour of each part is in
[specs/custom-hud/](specs/custom-hud/README.md), the references in [HUD_REFERENCE_BOARD.md](HUD_REFERENCE_BOARD.md), the
user-facing options in [hud-settings.md](hud-settings.md).

## 1. Intent

Most Wanted's own mood (a grey city, paint on concrete, a police light at the edge of the picture) with the calm and
the speed of a modern racing game:

- **The road has the screen.** Everything sits in the corners or along the edges, small: two
  round instruments in the bottom corners and leaning panels cut from the same sheet as the menus. Nothing hides the road, apart from a page the player opened.
- **One look for one glance.** What is read while driving is large, short and always in the same place. What is read
  standing still is set in the reading face.
- **The situation decides what is loud.** Free roam is nearly empty, a race adds the place, a pursuit adds the police.
  A meter that has nothing to say is not drawn.
- **Nothing the original does not say.** The default HUD shows what the original's shows, when it shows it. Everything
  else is an option that is off.
- **Quick.** Things arrive in 0.12 to 0.3 s, land with a little weight and stand still.

It reads the game's real data only ([specs/custom-hud/not-shown.md](specs/custom-hud/not-shown.md)).

## 2. Colour: one meaning each

The tokens are the `custom.*` skin keys (`ui/theme/custom/tokens/colours.rs`); alpha is applied in code and no
component names a colour.

| Colour | Tokens | It means |
|---|---|---|
| white | `text`, `text_secondary` | information |
| amber (the HUD theme's accent) | `accent`, `nav` | you: your place, your progress, your route, what you have selected |
| red | `danger`, `critical` | danger: police pressure, the red line, damage |
| blue and red together | the map's police icon | the light bar of a police car, nothing else |
| ice blue | `nitrous` | nitrous |
| violet | `speedbreaker` | speedbreaker |
| green | `success` | it went well: escaped, a rival beaten |
| near black | `ink`, `surface` | the panels under text |

`accent` is the colour of the chosen HUD theme (Options, HUD theme): amber in the built-in one. No state is told by
colour alone: nitrous is one bar and the speedbreaker five beats, each in its own place, the red zone has taller ticks, a warning its icon. High contrast, the colour-vision palettes and the opacity limits are in
[specs/custom-hud/visual-identity.md](specs/custom-hud/visual-identity.md).

**The map's colours are the theme's.** The map draws in the active theme's tokens (`theme.line`, `guide`, `success`,
`caution`, `danger`, `info`, `scrim`, `overlay`, [specs/ui-themes-tokens.md](specs/ui-themes-tokens.md)).

## 3. Type: two faces

| Face | Used for | Not for |
|---|---|---|
| **Saira Stencil One** | the speed, the place, a heat level, page titles, a call of up to three words | lists, sentences, anything read twice |
| **Saira** (condensed, medium to heavy) | everything that is read: menu rows, names, times, notices, hints | |

Both are bundled under the SIL Open Font License (`assets/fonts/`, with their licences) and stand upright;
only shapes lean. Digits share one width, so a value does not shift as it changes. A string is rasterised at the size
it is drawn, so it is sharp at any resolution. Sizes are named by the height of the capitals, in HUD units (2.25 px at
1080p); the table is in [specs/custom-hud/typography.md](specs/custom-hud/typography.md).

## 4. Shape

- **The lean.** Slabs, plates and list rows lean by 0.18 of their height, the way the original's lettering does. It is the
  only slant in the interface.
- **The round.** The minimap and the gauge are upright circles of one size, with one ring round them (`custom/dial.rs`).
  Nothing on them leans. They stand on a soft shade that fades out, not on a plate.
- **The panel.** What is read stands on a solid, near black, leaning panel with a little dust in it (`Parts::panel`). It
  has a clean edge and no frame.
- **The tile.** The one thing to see first (the place, the gear, the heat, a card's icon) stands on a solid tile of its
  colour with worn ink in it (`Parts::tile`), with dark figures on the accent.
- **The slash.** A thin leaning bar of the accent beside a panel closes a group (`Parts::slash`, `Parts::band`).
- **Over the world.** A text with no panel, a countdown for example, has a soft double shadow (`Parts::bare`).
- **Paint.** A page's title has one brush stroke under it, drawn from left to right as the page opens
  (`custom/art.rs` paints it in code). Grain lies in the dark of a menu, never over the world.
- **The slab.** The selected row is the one solid block of the accent on a menu page.

## 5. The driving HUD

- **The gauge** (bottom right): the revs as a round of ticks that swells towards the red line, the speed large in the
  middle with the gear under it, and on the ring what there is to spend: nitrous up the left side, speedbreaker up the
  right. The shift point turns the gear red. Details:
  [specs/custom-hud-cluster.md](specs/custom-hud-cluster.md).
- **The map**: the game's own map, redrawn in the theme's colours, in a round face at the bottom left, or as a faded overlay at the top centre.
- **The race**: the place on a tile of the accent with the lap and the distance on a panel beside it and the progress
  under them; the leaderboard, where the player's row is the tile.
- **The pursuit**: a police light bar over the state, the time and the bounty, with the heat on a tile; the cost while it
  rises, and the BUSTED/ESCAPING meter at the bottom centre: ticks that grow outwards from a white middle.
- **Calls and notices**: a call is one line in the upper middle for a moment, between two slashes; notices are at most two
  slim cards with their icon on a tile.

## 6. The menus

- The list is down the left with large rows; the scene beside it stays lit. The camera of the main menu turns the car
  out from behind the list.
- A settings page has the value of each row in a column, and beside the rows a card about the selected one.
- The results of a race or a pursuit start with the figure (the place, or the time), then the lines. Every other racer
  has a gap to the player, not to the winner.
- The keys of the current device are along the bottom right, and each can be clicked.

## 7. Motion

Rows come in from the left one after the other (22 ms apart), the slab glides to the selected row and a light crosses
it once. A value that jumps pulses once. Nothing blinks for longer than the state it stands for.
`motion_reduction` draws everything at rest: the same information without movement.

## 8. Options and previewing

Every option is a `[custom_hud]` key ([hud-settings.md](hud-settings.md)): `scale`, `text_size`, `opacity`, `map_mode`,
`map_opacity`, `map_zoom`, `high_contrast`, `palette`, `motion_reduction`, and the switches for `world_markers`,
`race_info`, `pursuit_info`, `advanced_telemetry`, `free_roam_extras` and `notifications`. The HUD is laid out in a 16:9
content box inside a safe area, so 21:9 and 32:9 keep the groups together
([specs/custom-hud/layout.md](specs/custom-hud/layout.md)).

`nfsmw play --ui-style custom --hud-scenario <name> --screenshot out.png --muted` renders a fixed state offscreen, and
`scenario <name>` in the dev console switches to one while the game runs
([specs/custom-hud/dev-scenarios.md](specs/custom-hud/dev-scenarios.md)).
