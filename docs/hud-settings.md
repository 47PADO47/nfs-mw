# HUD settings

The `[custom_hud]` and `[hud_extras]` tables of the config file hold the options of the Custom HUD (`ui_style = "custom"`): a preset, the
display size, the map, which information shows, notifications, accessibility, the camera and feedback. By
default the HUD shows what the original's shows; `[hud_extras]` holds what goes past that. Code:
`crates/nfsmw/src/settings/hud/`. The tables are set on the **HUD** page of the options (in every style; see below), in
the config file, or from the console.

## The HUD options page

Options, then HUD (after Player, in the main menu's and the pause menu's categories). One row per key, in the table's
order, with the map's orientation (the `minimap` setting, North up or Heading up) and the speed units after the map's
zoom. Numbers step in fixed amounts and stop at their ends (scale by 0.05; opacity, text size and the 0 to 1 rows by
0.1; map opacity by 0.05; map zoom by 0.25); the camera shake, speed FOV intensity and HUD volume rows are sliders.
Choices cycle; switches flip. The map mode row offers off, compact (a small, fainter map and the turn-cue chip) and centered (the map at the top centre of the screen; the name is kept from when it was in the middle); the expanded view
stays the `MapExpand` action's. Picking a preset applies its six options at once. Every row applies on the next frame and is
written to its table when the page is left, and a saved profile keeps the tables too.

Under the Custom style the page's last line sums the result up ("Minimap, information like the original, high
contrast"); under another style it says that most rows are for the Custom style. `nfsmw view-screen Options.fng
--options --category hud --screenshot out.png` shows the page offscreen.

```toml
[custom_hud]
scale = 1.0                # 0.75 to 1.5
map_mode = "compact"       # off, compact, centered (top centre) or expanded
camera_shake = 0.5         # 0 (none) to 1 (as it is)

[hud_extras]
preset = "original"        # original or advanced
sounds = false             # the HUD's own sounds
```

## Keys and defaults

| Key | Values | Default | What it does |
|---|---|---|---|
| `scale` | 0.75 to 1.5 | 1.0 | HUD scale. |
| `opacity` | 0.2 to 1 | 0.9 | HUD opacity. |
| `text_size` | 0.8 to 1.5 | 1.0 | Text size. |
| `map_mode` | `off`, `compact`, `centered`, `expanded` | `compact` | How the road map shows. |
| `map_opacity` | 0.1 to 0.9 | 0.35 | The map's opacity. |
| `map_zoom` | 0.5 to 2 | 1.0 | The map's zoom. |
| `advanced_telemetry` | `true`, `false` | `false` | Extra telemetry, only values the game computes. |
| `race_info` | `true`, `false` | `true` | The race panel: place, lap, checkpoints, gaps. |
| `pursuit_info` | `true`, `false` | `true` | The pursuit panel: heat, units, bounty, backup, milestones, cooldown. |
| `free_roam_extras` | `true`, `false` | `false` | Cash, bounty and the distance to the next event in free roam. |
| `high_contrast` | `true`, `false` | `false` | Stronger plates and outlines. |
| `palette` | `default`, `deuteranopia`, `tritanopia` | `default` | Colours for colour vision deficiencies. |
| `motion_reduction` | `true`, `false` | `false` | Calmer HUD animation. |
| `camera_shake` | 0 to 1 | 1.0 | Multiplies the contact shake of every camera and the original cameras' terrain and vehicle noise; 0 is a steady camera. |
| `fov_intensity` | 0 to 1 | 1.0 | Multiplies how far the Dynamic FOV camera widens with speed; 0 keeps its rest FOV. |
| `haptics` | `true`, `false` | `false` | Controller rumble for HUD events, only when the player turns it on. |
| `hud_volume` | 0 to 1 | 0.8 | The volume of the HUD's own sounds, while they are on. |

`[hud_extras]`, everything off by default:

| Key | Values | Default | What it does |
|---|---|---|---|
| `preset` | `original`, `advanced` | `original` | Fills the options the player has not set (below). |
| `world_markers` | `true`, `false` | `false` | Markers over the road. |
| `notifications` | `all`, `important`, `off` | `off` | The HUD's own messages. Off still names each offence of a chase, as the original does. |
| `sounds` | `true`, `false` | `false` | The HUD's own sounds. The original's sounds always play. |

**Files of older builds.** `preset`, `world_markers` and `notifications` stood in `[custom_hud]` with the extras on by
default, and the settings menu wrote every key on each save. Those values say nothing about what the player chose, so they
are not read; they stay in the file. The one exception is `preset = "advanced"`, which was never a default.

A number outside its range is clamped. A value of the wrong kind (a string for a number, an unknown name) is reported
in the log and only that key is ignored; the others still apply. A config file without the table changes nothing.

The map's orientation is not a key of the table: it is the existing `minimap` setting (`fixed`, `rotating`, `off`).
The speed unit is the existing `speed_units` setting.
The accent colour of every Custom surface, the menus included, is the **HUD theme** (`ui_theme`: `bevy` cyan or
`remastered` gold, the HUD theme row of the options), not a key of the table; the route and the checkpoints stay the
signal yellow ([HUD_DESIGN_SYSTEM.md](HUD_DESIGN_SYSTEM.md) section 2).

## Presets

A preset fills only the options the player has not set: its values sit under the player's own, so an explicit value
always wins. Every preset covers the same six options:

| Option | Original | Advanced |
|---|---|---|
| `advanced_telemetry` | `false` | `true` |
| `free_roam_extras` | `false` | `true` |
| `world_markers` | `false` | `true` |
| `race_info` | `true` | `true` |
| `pursuit_info` | `true` | `true` |
| `notifications` | `off` | `all` |

Original is the defaults. Advanced also adds rows to the race and pursuit boards. Picking a preset applies its values to
those six options at once, and leaves the other options (the map, the sounds) as they are.

## The `hud` switch

The top-level `hud = false` still hides the HUD in every style. It is a separate key from the `[custom_hud]` table,
which holds only the Custom style's options.

## Console

`get custom_hud.<key>` and `set custom_hud.<key> <value>`, for example `set custom_hud.map_mode compact` or
`set custom_hud.camera_shake 0`. A switch with no value flips (`set custom_hud.haptics`). Console changes last for the
run. `get` lists every key. The camera multipliers apply on the next frame.
