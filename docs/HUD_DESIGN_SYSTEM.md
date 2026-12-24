# HUD design system: Rockport after dark

The visual source of truth for the **Custom** UI style (`ui_style = custom`): the driving HUD, the maps, the menus and
the results. It states the look and the rules; the behaviour of each part is in
[specs/custom-hud/](specs/custom-hud/README.md), the references in [HUD_REFERENCE_BOARD.md](HUD_REFERENCE_BOARD.md), the
user-facing options in [hud-settings.md](hud-settings.md).

## 1. Intent

Most Wanted's own mood (a grey city, paint on concrete, a police light at the edge of the picture) with the calm and
the speed of a modern racing game:

- **The road has the screen.** Everything sits in the corners or along the edges, small, on a shade that has no edge of
  its own. Nothing is a panel that hides the world, apart from a page the player opened.
- **One look for one glance.** What is read while driving is large, short and always in the same place. What is read
  standing still is set in the reading face.
- **The situation decides what is loud.** Free roam is nearly empty, a race adds the place, a pursuit adds the police.
  A meter that has nothing to say is not drawn.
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
| near black | `ink`, `surface` | the shade under text |

`accent` is the colour of the chosen HUD theme (Options, HUD theme): amber in the built-in one. No state is told by
colour alone: nitrous and speedbreaker also have their own places and their own ends of the dial, the red zone its
taller ticks, a warning its icon. High contrast, the colour-vision palettes and the opacity limits are in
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

- **The lean.** Ticks, slabs and gauges lean by 0.18 of their height, the way the original's lettering does. It is the
  only slant in the interface.
- **The tick.** A short leaning bar before a card, a notice or a row says what it is about by its colour. It takes the
  place of frames, top rules and boxes.
- **The shade.** Text stands on a dark gradient that runs out to nothing (`Parts::shade`, `Parts::band`,
  `Parts::card`). Text with no ground of its own has a soft double shadow (`Parts::bare`).
- **Paint.** A page's title has one brush stroke under it, drawn from left to right as the page opens
  (`custom/art.rs` paints it in code). Grain lies in the dark of a menu, never over the world.
- **The slab.** The selected row is the one solid block of the accent on a page.

## 5. The driving HUD

- **The dial** (bottom right): an open arc of ticks for the revs around the speed, small, with the gear in a tag. The
  ticks light in white, longer from the shift point on and longer again past the red line, where they are red. Nitrous and
  speedbreaker are two thin arcs at either side of it. The shift point brightens the gear tag; nitrous and speedbreaker
  tint the light behind the figure while they run. Details: [specs/custom-hud-cluster.md](specs/custom-hud-cluster.md).
- **The map**: an overlay at the top centre without a frame, roads drawn as smooth lines that fade out at the edge, or
  a tilted minimap at the bottom left. A dark casing under each road keeps it readable on a bright sky.
- **The race**: the place, large, with the lap and the distance beside it; the leaderboard with the player's row marked.
- **The pursuit**: the heat, the time and the state at the top right, the cost while it rises, and the
  BUSTED/ESCAPING meter at the bottom centre: ticks that grow outwards from a white middle.
- **Calls and notices**: a call is one line in the upper middle for a moment; notices are at most two slim plates.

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
