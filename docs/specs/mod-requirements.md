# What a mod needs, and its settings

A mod says in `mod.toml` what it needs from the player's machine, from the game and from other mods, and which settings it has. The game
checks the first before it loads the mod and draws the second, so a mod of files alone has both. This is a design of this project; the
original game has no mods.

Source: `libs/blackbox-modding/src/host/manifest/needs.rs`, `setting.rs`, `offer.rs`, `discovery.rs`, `order.rs` (reading and checking);
`crates/nfsmw/src/modding/other_games.rs` (where other games are), `backends/declared.rs` (the settings), `manager.rs` (what is shown).

## 1. Other games

```toml
[installs.nfsc]           # the files of Need for Speed Carbon
[installs.nfsmw2012]
required = false          # the mod loads without it and does less
config = "source"         # the host puts the folder under this key of the mod's configuration (bb.config)
```

- `required` is true unless the mod says otherwise. A mod that requires a game that is not there is not loaded, with the reason.
- The game knows `nfsc` (Need for Speed Carbon) and `nfsmw2012` (Need for Speed Most Wanted, 2012). Another id is refused when required.
- A folder counts when it holds files only that game has: `TRACKS/L5RA.BUN` and `TRACKS/STREAML5RA.BUN` for Carbon, `HAWAII/PVS.BNDL` and
  `SHADERS.BNDL` for 2012.
- Where a game is, first answer wins: `[installs] <id> = "<folder>"` in the game's config file (the Mods panel writes it), the environment
  (`NFSC_GAME_DIR`, `MW2012_GAME_DIR`), the older key `[carbon] folder`, then a folder next to this game's own. A folder that was given but
  does not hold the game is not passed over: the panel says which file is missing.
- `config` fills the lowest layer of the mod's configuration: the mod's own file and `[mods.<id>]` go before it, and `has_file` and
  `has_main_section` stay false when only the host filled something in.
- The folders are read at start. Nothing is written to them.

## 2. Parts of the game

```toml
[requires]
features = ["palmont"]
```

A feature is a part of this game that can be switched and that mods build on. The game lists its features with their state in its offer
(`modding/policy.rs`); a mod that needs one that is off, or that this version lacks, is not loaded, with the reason. Listed: `palmont`, NFS: Carbon's
city joined to Rockport (`carbon-world.md`), on when the player has switched it on and given the folder.

## 3. Other mods

`[dependencies]` (needed, with a version) and `[load] after`, `before` (order only) are in ADR 0005. Beside them:

```toml
[conflicts]
"other.mod" = "*"         # does not run beside these versions of it
[recommends]
"nice.mod" = ">=1"        # better with it; only shown
```

The mod that names the conflict is the one left out. Of two that name each other, one stays.

## 4. Settings

```toml
[[setting]]
id = "graffiti"           # a-z 0-9 _ . -
label = "Graffiti"        # text, or a message id of the mod's catalogue; so is help
help = "Paint on walls."
kind = "toggle"           # toggle | slider | list
default = true            # toggle: false when left out

[[setting]]
id = "strength"
label = "Strength"
kind = "slider"
min = 0.0                 # 0 when left out
max = 2.0                 # 1
step = 0.1                # 0: no steps
default = 1.0             # the highest value

[[setting]]
id = "style"
label = "Style"
kind = "list"
choices = ["Old", "Neon"]
default = "Neon"          # the first choice
```

- At most 64. A manifest with a setting that does not fit is refused as a whole, with the reason, so a typing error is seen.
- They are rows of the Mods page, under the mod's switch, and of the Mods panel, and are saved as the `bb.menus` rows are
  (`[mod_values.<id>]`). A row a mod registers from code under the same id stands; the declared one is left out.
- Content asks them with `when`, now in the `[set]` of a replacement set ([api-replace.md](../modding/api-replace.md)):

| `when` | holds while |
|---|---|
| `"graffiti"` | the toggle is on, the slider is above its lowest value, the list is not at its first choice |
| `"!graffiti"` | the opposite |
| `"style = Neon"` | the list is at that choice |
| `"style != Neon"` | it is at another |

A change shows at once, like any choice of a replacement set. A `when` that names no setting or no choice of the mod refuses the set.

## 5. Tests

`manifest/tests.rs`, `setting_tests.rs`, `discovery/tests.rs`, `order/tests.rs`, `table/config_tests.rs` in `libs/blackbox-modding`;
`other_games_tests.rs`, `backends/replace_tests.rs` in `crates/nfsmw/src/modding`.

## Manager metadata

The optional table below is independent of the plugin ABI. Earlier builds ignore it.
Use the existing mod fields for `authors` (an array), `description`, `license` and `version`.
The title falls back to the name and then the ID.

```toml
[manager]
category = "world"
min_game = "0.1.0"
homepage = "https://example.org/project"
credits = "Models by the scenery team"
changelog = "Adjusted the roadside signs."

[dependencies]
"example.base" = ">=1.10.0"
```

All fields are optional. The minimum refers to the game's package version, independent of the build revision.
Both tools compare semantic versions, including prereleases and ignoring build metadata for precedence.
Older builds ignore `min_game` and do not enforce it. They may require a restart for a replacement pack
with this table. In builds that support the table, it never prevents live switching.
The existing dependency syntax accepts semantic version requirements.

Categories are `cars`, `traffic`, `police`, `world`, `textures`, `effects`, `sound`, `interface`, `gameplay` and `other`.
An explicit category wins. Without a known value the manager checks declarations, car roles, file paths and
name hints. A category never changes what loads. For a picture put preview.png or preview.jpg beside mod.toml.
