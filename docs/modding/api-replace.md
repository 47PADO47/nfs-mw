# Mod API: replacing and adding models and textures (`bb.content` 1.2)

Part of the [modding catalogue](README.md). Design: [ADR 0015](../decisions/0015-mod-content-replacement.md) and
[specs/mod-content-replacement.md](../specs/mod-content-replacement.md). This page is for mod authors, and for the agent that adds the
next kind of replacement (see [Adding a new kind](#adding-a-new-kind)).

**Status.** Built and unit tested: the set manifest, models (four fits), textures (PNG, DDS, texture packs; lazy), the option per kind,
priority and conflict rules, the old `TREES/` profile read as a set. Not yet run in the game window except where the spec says so.
Alternative maps, world patches and the world `environment` are applied when a world opens ([api-content-worlds.md](api-content-worlds.md#alternative-maps-environment-and-world-patches-bbcontent-12)); `bb.content` 1.2 `capabilities` and `report` are in the table and the SDK (`Content::capabilities`, `Content::replacement_report`).

## The idea in one paragraph

A mod drops **one small file per set** in `replace/` next to its `files/`: `replace/<set>.toml`. A set names the models and textures of
the game it takes the place of (or adds), and the files that hold the replacements. Every set belongs to a **kind** (`trees`, `bushes`,
`street_lamps`, `road_textures`: any lower case name the mod picks). Each kind is one list option in the Gameplay options,
`<kind>_variant`, with the game's own value `original` and one value for every set a mod offers; the player picks one per kind. The
option shows only while some mod offers a value. **A mod needs no code**: the host reads the manifests and adds the values itself.

## A set

```toml
format = 1

[set]
kind = "street_lamps"             # the option group: option id street_lamps_variant
kind_label = "Street lamps"       # what the option is called (the first set of the kind that says counts); default: the kind, spaced
value = "mw2012"                  # this set's value in the option (default: the file name); a-z 0-9 _ -
value_label = "NFS Most Wanted 2012"
priority = 0                      # -1000..1000: who wins when two chosen sets replace the same thing
fit = "stand"                     # default fit of the models: height | row | stand | exact (below)
always = false                    # true: no option, applies whenever the mod is loaded (a mod's own fixes, never another game's content)
when = "style = Slim"             # optional; applies only while this holds for a setting the mod declares (docs/specs/mod-requirements.md)
source_game = "nfsmw"             # optional; a set made for a game this host has no reader for is refused
city = "palmont"                  # optional: rockport | palmont; the models are replaced in that city only (One city, below)

[files]                           # paths under the mod's files/, ending .BIN (the install's formats)
geometry = "REPLACE/LAMPS/GEOMETRY.BIN"   # the new solids (as a car's GEOMETRY.BIN); write them with blackbox_solid::write_geometry_pack
textures = "REPLACE/LAMPS/TEXTURES.BIN"   # the textures they use (as a car's TEXTURES.BIN); added to the world once

[fit]                             # optional limits, every key optional
spread = 1.25                     # 1..4  how much wider than the old footprint a replacement may be
squeeze = 0.5                     # 0.1..1 how far a tree may be squeezed sideways before it is made smaller
min_height = 0.7                  # 0..1  share of the old height under which the old model is kept
clearance = false                 # true: copies keep clear of the walls, rails, barriers and buildings next to them (Clearance, below)
settle = false                    # true: the copies of a stretch of trees stand on the real ground and off the road (Settling, below)

[[model]]                         # replace models of the game
targets = ["XT_LAMP_1A", "XT_LAMP_1B"]   # the game's solid names (case-sensitive); or target = "X", target_hash = 0x1234, target_hashes = [..]
model = "NEWLAMP_L0"              # the solid of `geometry` that takes their place
fit = "stand"                     # optional: this entry's fit

[[texture]]                       # replace a texture of the game ...
target = "ROAD_ASPHALT_01"        # by name, or target_hash = 0x...
file = "REPLACE/ROAD.png"         # .png, .dds or .bin under files/; or texture = "NAME" (a texture of [files].textures)
# alpha = "paint"                # a road strip whose alpha is its paint mask (docs/specs/road-surface-detail.md)

[[texture]]                       # ... or add a new one the set's models use
name = "NEWLAMP_GLASS"
file = "REPLACE/GLASS.dds"

[[add]]                           # place a model of `geometry` in the world (a scenery [[place]]: model, pos, yaw|rotation, scale, coarse, mirror, collision)
model = "NEWLAMP_L0"
pos = [120.0, -40.0, 3.0]
```

At least one `[[model]]`, `[[texture]]` or `[[add]]`. Unknown keys refuse the set; a refused set is logged (`mod <id>: replacement set
<path> is not added: <reason>`), listed by `Bridge::replacement_report`, and the others still load. A value (`kind` + `value`) that an
earlier mod already provides is refused. A target is replaced once per set.

## Models

- A replacement keeps the **identity** of the solid it replaces: its name hash, flags, pivot, polygon count and density. Only the geometry
  changes. Textures: every texture a model names must be in the set's pack or among its added textures when the set has a `textures` pack
  (a set with no pack uses the game's own textures).
- `_DEINST` world-space copies of a solid (the game bakes most trees into per-place copies) are replaced too, fitted stretch by stretch.
- **Fits** (what `fit` means; `FitLimits` is the `[fit]` table):

| `fit` | For | Rule |
|---|---|---|
| `height` | one tree | scaled evenly to the old height, origin on the ground, never wider than `spread` times the old footprint (squeezed, then made smaller) |
| `row` | a stretch of trees | one copy per stretch of the old geometry, on that stretch's floor |
| `stand` | lamps, signs, barriers, buildings, bushes | scaled **evenly to fit inside the old box**: footprint within `spread` times the old, height within the old; centred on the old box; its lowest point on the old floor. The model's origin does not matter |
| `exact` | a model authored in the old solid's frame | used as it is, only when its box stays inside the old box grown by `spread` |

A model that cannot be fitted within the limits is **not used**: the solid keeps the game's own (a rule, not an error; nothing is
logged). In a world-space copy every fit is cut into stretches like `row`/`height`.

### One city

Palmont (Need for Speed Carbon's city, joined to Rockport) uses many models by the same name as Rockport. A set with `city = "palmont"`
replaces them in Palmont only, `city = "rockport"` in Rockport only: what stands there, and the pieces it breaks into. In its city it goes
before a set that holds everywhere, whatever the priorities; between two sets for the same city the priority decides. Such a set can add
textures and models, but not replace a texture of the game, because a texture is one picture for the whole world: give the new model a
texture of its own. A mod that is only for Palmont also says `[requires] features = ["palmont"]`.

### Clearance

`[fit] clearance = true` (default `false`; for low growth: bushes, grass, hedges) makes the `height` and `row` copies of a set **keep off
the solid objects next to them**. `spread` lets a copy be wider than the stretch it replaces (the 2012 bushes are 1.5 times as wide as the
2005 ones), and beside a guard rail or a concrete barrier that grows the grass through it. Once per section, when its loader thread rewrites
it, the host lists the section's **objects**: the scenery instances whose name begins `XW_` (walls, guard rails, barriers) or `XB_`
(buildings), except hedges (`XW_HEDGE*`, which are growth). An object is the oriented box of its solid's bounds as the instance places it
(the solid's bounds are remembered from every section parsed, so a rail of a shared section is known to the tiles that place it; a tile
that loads before it uses the world box the instance carries), and the heights it spans. Each copy is tested against the objects near it,
in plan (convex quadrilaterals, the separating axis rule) and in height (the copy's range against the object's, 10 cm of slack):

1. the copy is made **narrower in 4 steps** (a geometric series) from the width it was placed at down to the width of the stretch of the old
   geometry it replaces (`base`), and never below what `squeeze` and `min_height` allow (its height follows at `width / squeeze`, and may not
   fall below `min_height` of the height wanted); the first width that clears every object is used;
2. a copy that touches an object even at that width **keeps it** (the old bushes stood there too; counted as *held*);
3. a copy whose **foot is inside an object** is left out. A solid left with no copy keeps the game's own model.

A solid modelled around its own origin (`height` on a single bush) is tested at every place the section puts it and made as narrow as the
tightest one needs; it is then not shared with the other sections' (the fitted-solid cache is skipped for it). `stand` and `exact` are never
cleared (a lamp or a sign is itself an object, and `exact` is the author's word). Objects not named `XW_`/`XB_`, world-space `_DEINST`
objects and the road surface are not considered. The cost is one pass over a section's instances plus a few quadrilateral tests for each
copy near an object, once when the section is loaded. `Active::clearance()` reports what it did (`Tally`: copies looked at, narrowed, held,
left out).

### Settling

`[fit] settle = true` (default `false`; for trees) makes the copies of a **world-space stretch** (a `_DEINST` solid, a `row` or a `height`
swap that the game cuts into stretches) **stand on the real ground and off the road**. The placement puts each copy on the lowest vertex of
the old cell it replaces, which is the ground only where the old geometry reached it; the 2005 tree lines are crowns without trunks whose
lowest leaves hang metres above the ground, so a replacement stood on that floor has its trunk ending in the air, and a cell on a slope
puts its lowest vertex under the ground at its middle, so a tree there sinks. Once per section, when its loader thread rewrites it, the host
reads the section's **terrain** (the triangles of the solids named `TRN_*`, and of the world-space copies of walls and buildings, `XW_`/`XB_`:
the visible ground and what stands on it), the world's **road network** (`blackbox_roads`, read when the world opens: each centre line as short
pieces with the half width of the outermost lane a vehicle drives on) and the objects of `clearance`. Each copy is then settled in this order
(`replace/settle.rs`; every number is a named constant there):

1. **Ground.** The terrain surface under the foot nearest to where it was placed, from 12 m below it to 3 m above it. A foot more than 0.3 m
   off it is put on it, unless the top of a wall or building holds it up (within 0.6 m of the top and 0.5 m of the plan: a tree line whose
   crowns begin on a wall's top stands on the wall). A lowered copy keeps its top where it was, growing to the scale cap and the `squeeze`
   limit; a raised one keeps its top and at least 60 percent of its height scale. No terrain in the window: the foot is left as placed.
2. **Off the carriageway.** A foot closer than 1 m to the edge of a carriageway (a road whose height is within 3 m of the foot's: a bridge
   over the tree, or a road under it, is another road) is moved straight away from the road to that margin when that is at most 5 m and the new
   place is on no other road (a junction); otherwise the copy is left out. The moved copy is put on the ground again.
3. **Over the road.** A crown whose underside is under 4.5 m above a road it reaches over (the road below it, or within a metre above it) is
   narrowed until it reaches at most 0.5 m over the edge of the carriageway; a copy that would lose more than half its width is left out.

A copy that is in the way of none of these is left exactly as placed, a solid left with no copy keeps the game's own model, and a section
with no terrain solids or a world with no road network skips the step that needs it. A single tree that the scenery places with a matrix
(`Frame::Local`) is not settled: its foot is the scenery's own point. `Active::settled()` reports what it did (`Settled`: copies looked at,
feet lowered and raised, copies moved, crowns narrowed, copies left out). The cost is one pass over the terrain triangles of a section that has
such a copy (a plan grid of 16 m cells) and a few distance tests to the road pieces near each copy, once when the section loads.

### Signs and lamps that glow

A shading group of effect 0 with flag `0x40000000` glows at night with the colors of its texture, on any model of a set. It also lights
the street before it (F8 "Sign and window lights"). A glowing face under 0.8 m² is a lamp: its largest side lights the street and the
smaller sides only glow. A larger face is a sign, and each side lights its own way. Faces must stand upright, and the light has the
average color of the texture, so a dark sign gives little light.

## Textures

- **Targets** are looked up by name hash in every section the game streams and in the global textures. Any size: a larger or smaller
  picture is stretched over the same surface. Mips: a PNG gets a full chain; DDS and packs keep theirs.
- **Formats.** BC1/BC2/BC3 (DXT1/3/5) pass through. PNG, uncompressed DDS, BC4, BC5, BC7 are decoded to RGBA8 and stored as BC1 (no alpha),
  BC3 (alpha), or A8R8G8B8 when a side is not a multiple of 4 (`format = "auto"`). `format = "bc1" | "bc3" | "rgba8"` forces one;
  `max_size = N` halves a picture (or drops top mips) until a side is at most N.
- **State.** The replacement keeps the replaced texture's name hash **and its draw state** (alpha mode, blend, sidedness, tiling): the
  game's materials were authored for it. `state = "file"` takes the picture's own.
- **When.** A file is read and decoded the first time a section holding the texture loads, on a loader thread, once for all sections. The
  file may be a [lazy file](api-content.md#lazy-files): a mod can make a texture from another game's file by byte range at that moment.
  A file that cannot be read is logged once and the game's texture stays.
  Big pictures get their finest levels only near the camera ([texture streaming](../texture-streaming.md)). DDS files and plain packs in
  DXT formats cost the least memory, because those levels stay in the file.
- **Prepared pictures.** Compressing a PNG takes much longer than reading the result, so the texture it becomes is kept in the player's
  cache folder (`cache/pictures`, next to the driver's compiled pipelines) and later starts read that. The entry belongs to the bytes of
  the file, `format`, `max_size` and the version of the code that prepares it: change any and the picture is prepared again. There is
  nothing for a mod to do, and the folder may be deleted at any time. It holds 512 MB at most; the textures unused the longest go first.
  A damaged entry is made again, and with a full or read-only disk the game prepares the pictures at each start. DDS files and packs in
  DXT formats need no preparing and are not kept there.
- **At start.** The sets the saved choices make take effect when the install is handed to the mods (`Mods::set_install`), before any scene
  loads the world: the shared sets and the global textures are rewritten once, when they load, so a set that took effect in the first frame
  would miss what loads before it (found by running a texture set offscreen: with the saved choice only published in the first frame the
  first screenshot showed the game's own road). Run offscreen with the choice saved
  and the replacement is in the first screenshot.
- **A choice made with the world open.** The options are in the game's own menus, in the process that already opened the world, so a
  player turns a texture set on with the world loaded; that is the common case and it must work. The map tiles are streamed again (their
  textures change within seconds). The textures of the **shared sets** (`V`, `X`, `Y`, where most of the road, the ground and the props'
  textures are, loaded once when the world opens) cannot be streamed again cheaply, so the host draws the new picture over the texture
  the upload made: a **texture redirect** (`RenderBackend::redirect_texture`, as the animated textures use), picture by picture, made on a
  worker thread (a road strip is 130 ms of resizing) and shown a few at a time within the upload budget. Turning the set off removes the
  redirect, or, when the world opened with the set on, redirects to the game's own texture, which was kept when the set first replaced it
  (`replace::original`; only the textures a set replaced, once each). Before this was built (found in playing: the Road textures option
  turned on in the menus, the asphalt unchanged), a change reached the tiles but not the shared textures until the process was restarted.
  The **models** of the shared sets (most props) are read again with the replacements now in effect, on the loader threads; only the ones
  that came back different are uploaded, then the tiles that draw them are streamed again. The old models are freed after that. A
  multiplayer session keeps its models until it ends.
- **Limits.** The **global textures** (`InGameA`), the sky and the shapes of the activity markers were made when the world opened and follow
  at the next start of the game, not at the next drive.

### Texture variation

While the player has **Texture variation** on (F8, Materials), a tiled wall of a mod can be varied like the game's own
(`docs/specs/texture-variation.md`). The diffuse texture asks for it with the end of its name; a host without the feature reads it as
any other name.

| End of the name | Meaning |
|---|---|
| `~U24` | slides along u; the offset changes over about 2.4 m (tenths of a metre, 5 to 77). Take nine tenths of a repeat |
| `~V60S4` | slides along v over 6 m, by quarters of the picture (2 to 15 equal panels), so joints meet |
| `~U40P` | one panel: only its large stains move, over 4 m |

The offsets are fixed in the world, so use it for things that stand still: on a prop that gets knocked away the picture would swim.
Stored names are cut at 23 characters; the ending must fit.

### Reflective sign faces

The **Player headlights** option lets road signs return the driver's beams at night. Replacement images that
keep a recognised road sign texture name inherit its finish. For a new face, end its diffuse texture name in
`_RETRO` (e.g. `EXIT_7_RETRO`) or `_RETRO_OLD` for worn sheeting. Keep the suffix within the pack's name
length limit. The renderer reads the texture name, independent of the image filename.

Use a separate material for the front with its normals pointing towards approaching cars. Give backs, posts
and frames their own unmarked textures. Both the lettering and background return their printed colours.
The separate `ROAD_STUD_OPTICS` name is for pavement reflectors with a bright insert and a dark housing.

## Options, choice and conflicts

- Option id `<kind>_variant`, list, first value `original`; shown while it has more than one value. The choice is saved as
  `[mod_values.nfsmw] option_<kind>_variant = "<value>"`. The Gameplay page draws them after its own rows (the variants group).
- Per kind exactly one set is chosen, plus every `always` set. The chosen sets merge: lowest `priority` first, then the mod that loads
  earlier, then set id; **the last to name a target wins**, and the clash is logged (`replacements: model 1234ABCD: a:x replaces what
  b:y replaced, and wins`) and listed by the report.
- A mod built before 1.2 that adds a value to `trees_variant` in code and ships `TREES/<VALUE>/profile.toml` still works: the game reads the
  profile as a set of kind `trees` ([effect-variants.md](effect-variants.md#profile-format-of-the-trees)). New mods declare a set.
- Replacements apply to sections as they load; added textures are uploaded once. `[[add]]` objects become map packs when a world opens (the city and alternative maps, not standalone worlds): grouped by 512 m cell, each pack loads while the camera is within 150 m of its objects; a choice made in a drive shows at the next world. The geometry file must be a plain file (not a lazy stub).

## Versioning, errors

- Files only: a 1.1 host ignores `replace/`. `bb.content` 1.2 adds `capabilities` and `report` (spec section 8) so a mod can check what the
  host does and read why a set was not taken. Errors go to the log with the mod id and the reason, and to `report`; the game goes on.
- `format = 1` is the only number read; a new field is added in a minor version and a mod sets `format` only when it needs one.

## Adding a new kind

A kind is a name, not code. For one more family of props or textures (say bushes, signs, road textures):

1. **Find the targets.** The game's solid names and texture names are in the install's section files (`blackbox_solid::read_solids`,
   `blackbox_tpk::read_texture_packs`); hash with `blackbox_hash::bstring_hash` if you only have hashes. Group the names of the same
   family (all levels of detail of a bush are separate solids: list each in `targets`).
2. **Convert the models** with your converter into solids (`write_geometry_pack`) and textures (`write_tpk`, or ship PNG/DDS), origin and
   scale in metres, z up. Pick the fit: trees `height`/`row`, everything with a footprint of its own `stand`, authored-to-frame `exact`.
3. **Write `replace/<kind>-<value>.toml`** as above: `kind`, `value`, `value_label`, `[files]`, `[[model]]`/`[[texture]]`. One file per
   offered value; two mods may offer values of one kind.
4. **Declare the files in your converter's output**, under `files/`; write the manifest last (the host re-reads manifests while a chosen
   value has no set, so a converter that works on a thread may finish after the game starts). The 2012 mod's example:
   `mods/nfsmw-2012-content/src/trees/` (`replace_manifest`).
5. **Test**: parse with `blackbox_modding::content::parse_replace_set`, build with the host's `Active` (`crates/nfsmw/src/modding/content/replace/tests.rs`
   shows generated solids and sections), then run offscreen: `nfsmw view-world --muted --screenshot out.png` with the value chosen
   (`[mod_values.nfsmw] option_<kind>_variant`).
6. Nothing in the game changes: no option row, no host code. Only a kind that needs new **behaviour** (collision of a replaced prop, a
   different draw path) needs host work: add it in `replace/active.rs` and document it in the spec.

## Worked examples

**Replace a street lamp** (`mods/example-replace` writes this):

```toml
format = 1
[set]
kind = "street_lamps"
value = "slim"
value_label = "Slim lamps"
fit = "stand"
[files]
geometry = "EXAMPLE/GEOMETRY.BIN"
textures = "EXAMPLE/TEXTURES.BIN"
[[model]]
targets = ["XB_LAMPPOST_A_00"]
model = "SLIM_LAMP"
```

**Replace a road texture** with a PNG, no geometry:

```toml
format = 1
[set]
kind = "road_textures"
value = "fresh"
value_label = "Fresh asphalt"
[[texture]]
target = "ROAD_ASPHALT_01"
file = "EXAMPLE/ASPHALT.png"
format = "bc1"
max_size = 1024
```

**Add a prop**: `[[add]] model = "BENCH" pos = [x, y, z]` in a set with `[files] geometry`.
**Models authored in the old solid's frame** (`mods/nfsmw-2012-content/src/signs/`, kinds `road_signs` and `traffic_lights`): when the mod knows the
box of each solid it replaces it can turn, scale and place its model itself, and say `fit = "exact"`: the host uses the model as it is
when it lies inside the old box grown by half of `spread - 1` and 5 cm. Such a model may hang below its origin (a signal head), and its
position markers (authored lights, `docs/specs/environment-prop-lights.md`) are kept, placed like its vertices.

**Add a prop** (parsed; placement by the host is still open, see the spec): `[[add]] model = "BENCH" pos = [x, y, z]` in a set with `[files] geometry`.
