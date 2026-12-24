# Mod files: roads (`roads/`)

A mod can say which textures are roads, and how the road options of F8 (Roads) show on them: wear, stains, leaves, worn paint and the
rest. That way every city keeps a style of its own, and the player sets it with the mod in the Mods panel (F3). The renderer
side is in [specs/road-surface-detail.md](../specs/road-surface-detail.md), "Looks". The pictures themselves are replaced with a set in
`replace/` ([api-replace.md](api-replace.md)).

`roads/<name>.toml` in the mod's folder:

```toml
format = 1
look = "palmont"                       # "rockport", "palmont", or a name of your own (four in all)

asphalt = ["TRN_MYROAD_01_D"]          # stored names, or hashes like 0x1234ABCD
marking = ["TRN_MYROAD_YL_01_D"]       # with lines on it
concrete = []
concrete_marking = []

join_tint = [0.92, 1.0, 1.1]           # linear light; see below

[amounts]                              # each a number, or the id of a [[setting]] of this mod
tone = "wear"                          # patches of another tone, and grime
wheel_paths = "wear"
paint_wear = 1.0                       # worn, dirty and older paint
stains = 1.3                           # oil, tar and rubber
skids = 1.5                            # skid marks
leaves = "leaves"
detail = 0.7                           # the close-range grain
brightness = 1.0                       # of the asphalt, not of the paint
```

- An amount multiplies what F8 says: 1 is as F8 says, 0 is none of it, 4 is the most. What is switched off in F8 stays off.
- The roads of the game and of Carbon's Palmont are known already. A file needs the lists only for textures the game does not know or
  that belong in another list; the lists may be left out.
- What is left out keeps the look's own value: 1 for everything, except in `palmont`, which has few leaves and tyre marks and more oil.
- Two mods can work on the same look. The later one in the load order counts.
- A look other than `rockport` may have lanes of 3 to 6 m a picture and junction pictures of 10 or 20 m.
- `join_tint` is for the roads that lead from Rockport to Palmont. They start with Rockport's amounts and with their asphalt times this
  tint, and end as Palmont's.

A slider for an amount, in `mod.toml`:

```toml
[[setting]]
id = "leaves"
label = "Fallen leaves"
help = "Leaves along kerbs."
kind = "slider"
min = 0.0
max = 2.0
step = 0.1
default = 0.3
```

A change shows at once. A mod with only `replace/`, `roads/` and the files they use can also be switched on and off while the game runs.
