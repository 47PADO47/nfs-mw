# Custom HUD: visual identity and tokens

The look of the Custom HUD and menus as data: the design rules, the colour tokens, the accessibility variants, opacity,
scale and motion. Every value lives in one place, `crates/nfsmw/src/ui/theme/custom/tokens.rs` (PR 5), and no widget
names a literal colour. Index: [README.md](README.md). Decision: [ADR 0013](../../decisions/0013-custom-hud.md).

Evidence: everything here is **[ours]**, a design choice of the rewrite following the owner's brief. The hex values the
brief gives are marked *(brief)*; the rest are starting points to be checked on screen in PR 5 and PR 12.

## 1. Design rules

The look itself is in [the design system](../../HUD_DESIGN_SYSTEM.md): the leaning panel, the round pair, the tile, the slash, the two
faces and what each colour means. Rules every component follows:

1. **The road stays visible.** No element sits in the central road view except the translucent map, the world markers and
   a call that is gone within seconds.
2. **No permanent decoration.** No outlines, borders or glow. A panel is only as large as what stands on it, and the dust
   in it is faint. Brush strokes belong to the menus.
3. **No flashing.** Escalation is shown by contrast, weight and size, and by a one-shot pulse at most. Nothing turns the
   whole screen red.
4. **Never colour alone.** Every state that has a colour also has a word, an icon, a length or a place. This makes the
   colour-vision palettes a comfort, not a requirement.
5. **Only real data.** A widget whose data is `None` is not drawn. There are no placeholder dashes for missing metrics.
6. **One meaning per colour,** the same on every screen.

## 2. Colour tokens

Colours are `[r, g, b, a]` in the code (`tokens/colours.rs`, where the values are). The token names are the skin keys the
Custom components read, under the `custom.*` prefix, merged into the skin like the existing `theme.*` keys
([ui-themes-tokens.md](../ui-themes-tokens.md)).

| Token | Use |
|---|---|
| `text`, `text_secondary` | information, and what supports it |
| `ink`, `surface`, `surface_raised` | the panel behind text, a plate, a raised plate |
| `rule` | tracks, empty segments |
| `accent`, `on_accent` | the player's own: the selected row, their place and progress; and the text on it |
| `nav` | the route, the active checkpoint, the turn cue |
| `success` | escaped, a rival beaten |
| `caution` | a degraded state |
| `danger` | police pressure, the red line |
| `critical`, `critical_text` | a critical warning |
| `nitrous`, `speedbreaker` | those two gauges, nothing else |

**Accent family.** The existing `ui_theme` setting keeps choosing the accent (the `secondary` colour of
`ui/theme/custom/palette.rs`). Only `accent` follows it; the others keep their meaning in either family.

**Critical is distinct by treatment.** A critical warning has a solid ground and its icon on a tile in `critical`;
it is never drawn below 0.8 alpha.

## 3. High contrast

`[custom_hud] high_contrast = true` replaces the token values after the palette is chosen:

| Token | High contrast |
|---|---|
| `text` | `#FFFFFF`, 1.0 |
| `text_secondary` | `#D5DDE5`, 1.0 |
| `surface` | `#000000`, 0.85 |
| `surface_raised` | `#1A1A1A`, 0.92 |
| `rule` | `#FFFFFF`, 0.50 |
| `nav` | `#FFD36A` |
| `success` | `#9AE8BB` |
| `caution` | `#FFA862` |
| `danger` | `#FF6B66` |
| `critical` | `#FF8A85`, text on it `#000000` |

It also draws a one-unit `text`-coloured outline (alpha 0.6) around every plate, raises the minimum text weight one step
(see [typography.md](typography.md) section 4) and gives the map's roads a dark under-stroke so they read over bright
scenery.

## 4. Colour-vision palettes

`[custom_hud] palette = default | deuteranopia | tritanopia`. A palette replaces only the hues that carry meaning; `text`,
`text_secondary`, `surface`, `surface_raised` and `rule` do not change. The replacements come from the Okabe and Ito
colour-blind-safe set, lightened where a dark plate needs it.

| Token | `default` | `deuteranopia` (red-green) | `tritanopia` (blue-yellow) |
|---|---|---|---|
| `nav` | `#F4B942` | `#F2F4F7` (cool white) | `#F2F4F7` (cool white) |
| `success` | `#7DCEA0` | `#56B4E9` (sky blue) | `#009E73` (bluish green) |
| `caution` | `#E8873A` | `#E69F00` (orange) | `#CC79A7` (reddish purple) |
| `danger` | `#F04452` | `#D55E00` (vermilion) | `#F04452` |
| `critical` | `#FF5A55` | `#F0E442` (yellow) | `#FF5A55` |

Order of application: palette, then high contrast (which brightens the palette's hues by the same rule as section 3).
The pairs to keep apart, checked with a colour-vision simulator in PR 5 and recorded here: `success` against `danger`
(escaped against pursuit), `caution` against `danger` (shift point against red line), `nav` against `success` (route
against confirmation). **[unconfirmed]** until that check.

## 5. Opacity

- `[custom_hud] opacity` (0.2 to 1.0, default 0.9) multiplies the alpha of every Custom HUD node.
- The map has its own `[custom_hud] map_opacity` (0.1 to 0.9, default 0.35), applied to the road layer; the map's markers use
  `opacity` like the rest of the HUD so the player arrow and confirmed cops stay legible.
- **Floor.** A critical notification and the vehicle-disabled warning never draw below 0.8 alpha, whatever `opacity`
  says: a safety message must stay readable.
- Plates fade with their content; a plate never stays behind faded text.
- The whole HUD fades when a menu opens over the game, when a cutscene takes it off, and on the way back
  (`hud/passage.rs`; times in [menus.md](menus.md) section 2.1).

## 6. Scale

- `[custom_hud] scale` (0.75 to 1.5, default 1.0) scales every Custom HUD element about its anchor. It does not move anchors
  (see [layout.md](layout.md)).
- `[custom_hud] text_size` (0.8 to 1.5, default 1.0) scales text only, on top of `scale`. A plate grows to fit; a row that
  would overflow its zone wraps or elides with an ellipsis, never overlaps another zone.
- Menus have their own scale (1.0 for now) and take `text_size` but not `scale`, so the HUD scale is separate from the
  menu scale, as the brief asks.
- Sizes in this spec are HUD units at scale 1: the presenter's 480-unit-high canvas
  ([hud-viewport.md](../hud-viewport.md)).

## 7. Motion and transition durations

One table in `tokens.rs`, so every transition is tuned in one place. All animation runs on elapsed time from the frame
clock (`CustomFeedCell`), never on frame counts.

| Name | Duration | Used by |
|---|---|---|
| `fade_in` | 150 ms | any element appearing |
| `fade_out` | 250 ms | any element leaving |
| `slide` | 200 ms, 12 units | notifications entering, the race strip arriving |
| `pulse` | 400 ms, one shot | nitrous activation, checkpoint confirmed, heat up |
| `mode_change` | 300 ms | free roam, race and pursuit layouts crossfading |
| `map_mode` | 300 ms | map mode changes |
| `map_zoom` | 250 ms | zoom steps (a critically damped spring on the view radius) |
| `speed_spring` | about 60 ms settle | the speed scale ([telemetry.md](telemetry.md)) |
| `delta_hold` | 2.0 s | the bounty delta before it fades |

**Messages are one family** (`custom/arrive.rs`): the race's calls, the notices at the side, the countdown and the card at
the end of a chase. The ground opens from 30 percent in 0.20 s, the words rise 6 units onto it from 0.02 s on, and one light runs over it. It
goes in 0.14 s, the words first. Two that come together never lie over each other: a line that follows another in the same
place takes over its panel, which changes its width while the old words leave at the top and the new ones come from below;
notices stand under each other, and the lower one moves up as the upper one goes.

**Motion reduction** (`[custom_hud] motion_reduction = true`): slides become fades in place, pulses become a static highlight
held for the pulse's duration, map zoom and mode changes become 150 ms crossfades, and the speed scale keeps its spring
(it is a reading, not decoration). Nothing is removed: the same information arrives, without movement.
