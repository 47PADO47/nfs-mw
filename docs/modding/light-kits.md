# Accessory light kits

A content mod can supply a [light-kit.toml](../../mods/underglow/light-kit.toml)
beside its manifest. The last valid catalog in the active mods' merge order
supplies a Visual subcategory for customizable cars. Restart after changing mods.
This feature uses the existing component rows and cart. It requires no plugin code.

`name` labels the subcategory. Each of the following arrays contains 2–32 entries.
Every entry has a display `name` and a stable `id` made of ASCII letters, digits
and underscores, unique within that list. Keep the first entry as the default.
Reserved console choices include `off`, `stock`, `default`, `empty`, `none` and `0`.

| List | Additional fields | Saved slot |
| --- | --- | --- |
| `types` | `effect` is `off` (first only), `steady`, `breathe`, `pulse`, `scan` or `fade`. Animated types require a `period` of 0.6–60 seconds. `price` is 0–100000, zero for Off. | `light_type` |
| `colors` | `rgb` and `fade` are sRGB triples of bytes. The latter is the second color for a fade. | `light_color` |
| `brightness` | `gain` multiplies intensity, from 0.1 to 3.0. | `light_brightness` |
| `placement` | `strips` contains one or more of `sides`, `front`, `rear`. | `light_placement` |

For a session preview use `vehicle set light_type solid`, then
`vehicle set light_color cyan`. Use `vehicle set light_type off` to remove it.
Only a garage checkout saves purchases. The original career record is unchanged
by the light fields. The per-car extension holds their IDs and ignores unavailable
options when loading. Different catalogs should use distinct IDs for different parts.

The native renderer draws all of a car's strips as one soft light under its floor,
bounded by the body's outline and shaded by the tires. It is brightest under the car
and fades going outwards. Wet roads also mirror the lit gap below the body. It uses
the existing light grid and allocates no shadow maps or fog lights.
The outline follows the fitted body's bounds and suspension pose.
