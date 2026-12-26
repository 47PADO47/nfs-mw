# Mod manager

The Mod manager lists the mods the game found, with an on/off switch for each one, on the Mods page of the options.
It is a menu of the game's own front end, reached from Options like the other categories. This spec covers what the
player sees, what a switch saves, and when it takes effect. What a mod can ask for and the settings it declares are in
[mod-requirements.md](mod-requirements.md); the Mods panel of the developer tools shows the same mods with more detail (section 5). The mod loader itself is in
[ADR 0005](../decisions/0005-native-mod-plugins.md); the menu screens are in [frontend-menus.md](frontend-menus.md).

Source: `crates/nfsmw-config/src/modding/manager.rs` (the switches and their saving), `crates/nfsmw/src/frontend/mod_options.rs`
(the rows), `crates/nfsmw/src/ui/mod_icon.rs` (the icon). This is a design of this project, not a behaviour of the
original game: the original has no mod manager.

## 1. What is listed

- The Mods category is listed in the options (and in the pause menu's options) when the game has at least one mod to
  show: a mod that loaded, or a mod the loader refused that has a readable id (`mod.toml` parsed). With no such mod the
  category is not listed, as before.
- The page lists one switch per mod, in the order the mods loaded (refused mods follow, in the order the loader saw
  them). A mod that is both loaded and refused (a duplicate id) is listed once.
- Under a mod's switch stand its own rows: the settings it declares, and the rows it registered with `bb.menus`
  ([api-nfsmw.md](../modding/api-nfsmw.md)).
- A switch shows the mod's id, then its value (On or Off), and a note when the next start will change what this run did:
  - `(restart to unload)`: the mod is loaded now and its switch is Off;
  - `(restart to load)`: the mod is not loaded now and its switch is On;
  - the reason, when its switch is On but the game left it out (a missing dependency, another game that is not there).

## 2. What a switch saves

A switch edits the config file. For a mod that only replaces models and textures it takes effect at once (section 4); for any other at
the next start.

| `mods` setting (ADR 0005 section 6) | the switch edits | a mod's switch is On when |
|---|---|---|
| `all` (the default) | `mods_disabled`, the list of ids switched off | its id is not in the list |
| `allowlist` | `mods_allowlist`, the list of ids that may load | its id is in the list |
| `off` | nothing: the page is not listed, since no mod is scanned | not applicable |

- When the config file has a `[mods]` table (`docs/modding/api-config.md`) the list is written inside it (`disabled`, `allowlist`),
  where it wins over the legacy key; the `[mods.<id>]` tables of the mods' own settings are left as they were.
- The list is written with the other keys of the file left as they were, as the other settings are
  (`settings/write.rs`). The key is written even when the list is empty, so the file says what is switched off.
- A switch that cannot be saved (no config folder, an unwritable file, a broken TOML file) changes nothing and logs a
  warning. The row keeps its state.
- Settings are read at start. The page shows the state the file gives at the start of the run and updates each switch
  when the player flips it. A later edit of the file by hand is seen at the next start.

Why a running mod is not unloaded: a normal run loads mods at start and unloads them only at exit, because a mod's
function pointers, threads and statics could still be used after a unload (ADR 0005 section 3, "Unload and hot reload").
Developer runs (`--mod-dev`) reload a mod at a frame boundary; the manager does not use that path.

## 3. The icon

- The Mods category has its own picture: a puzzle piece with a switch cut out of it, 128 by 128 pixels, white on
  transparency (`assets/mods/mod-manager.png`). It is drawn at the full slot size, like the package pictures, because
  the drawing keeps a margin inside its 128 pixels.
- The picture is an original drawing made for this project and bundled into the executable. Its provenance and licence
  are in [assets/mods/README.md](../../assets/mods/README.md). Its fingerprint is pinned in `xtask/src/leak.rs`, so
  replacing the file needs that entry updated too.

## 4. Switched at once

A mod is switched while the game runs when all of this holds (`modding/live.rs`):

- it has no library, and no manifest table and no folder other than `replace/` and `files/` that the game reads at start-up;
- every one of its sets applies always and adds no objects to the world;
- every file in `files/` is one its sets name, so nothing else of the game reads it;
- it has no dependencies or conflicts, and no mod that is on depends on it or conflicts with it.

Such a mod is loaded even when its switch is Off, and only its sets are left out; the run's list of mods (`--parity` header) leaves it out.
The shared props and the tiles that use its models are read again, which takes a few seconds; what looks the same is left alone.

## 5. The Mods panel

F3, or Mods in the developer tools ([devtools.md](../devtools.md)):

- **Mods**: every mod with its switch, the ones that are on but not running first, with the reason. Left and right, or the arrows
  beside On and Off, switch a mod without opening it; it keeps its place in the list.
- **One mod**: its switch, its settings, what it needs, and what it changes: models, textures, files of the game it replaces, files it adds,
  and files of it that are not used because another mod's copy is. Back (Escape, B, or the Back row) returns to where the mod was opened, at
  the same row and with the same search; back on any other page closes the panel.
- **Overlaps**: every file more than one mod ships, and whose the game uses; and the same for models and textures.
- **Other games**: where each is ([mod-requirements.md](mod-requirements.md), section 1).

The console says the same: `mods`, `mods <id>` (or a part of it only one mod has), `mods who <file, model or texture>`.

## 6. The order the player gives

The launcher ([launcher.md](../launcher.md)) shows the winning mod first in Load order. Moving a mod saves a number for it:

```toml
[mods_priority]
"example.cars" = 12
```

- The number takes the place of the `priority` in the mod's `mod.toml`. The higher number wins; equal numbers keep the load order.
- Without the table every mod keeps its own priority, and nothing differs from a game without this feature.
- With it, replaced models and textures, worlds and translations are merged in the same order as files.
- An id no mod has does nothing. A value that is not a whole number is logged and left out. Neither keeps the game from starting.
- The One mod page of the Mods panel (section 5) shows the number in use and whether it is the player's or the mod's own.
- Dependencies still load before the mods that need them; the order says only who wins.

## 7. The launcher's Mods page

- Both panels group by category. The category selector counts installed mods, including those switched off.
  Search matches the title, ID, version, authors, description or category. On and Off follow the switch.
  Problems includes enabled mods that failed or have files overridden by another mod, plus unreadable folders.
  Needs restart selects mods that cannot be switched live. It describes the switch, independent of pending changes.
- In the launcher, Load order returns to priority order for dragging. The details tell which mod wins and let
  the player move the selected mod. A game's current layers stay in use until restart.
- The launcher uses discovery and order resolution without executing plugins. Only the game can report a
  failure in native code at load time. The shared manager checks dependency versions before suggesting a switch.
- Inventory shows logical file sizes and distinct names from the folder. Counts of texture files refer to
  containers or loose files. The game's loaded model and texture counts are shown separately.
- Adding a folder or zip copies it into a new staging folder. The launcher rejects unsafe archive paths,
  links inside the package, encrypted files and excessive sizes. It warns before importing native code.
  It checks the staged manifest again before installing.
- For an existing ID the launcher compares release versions and keeps the existing folder name. The profile's
  switch, priority and values stay in place. Local TOML settings follow the mod into its new folder.
  The old directory moves to a numbered slot beside the mods root. For a linked mod the launcher first
  makes an independent copy and moves only the link. If publication fails it renames the original back.
  Restore previous copy reviews and imports the latest backup as a standalone folder by the same steps.
- Removing asks first. A real folder goes to the recycle bin. For a junction or symbolic link only the link goes.
- Profiles saves named sets of switches and priority overrides to mod-profiles.toml beside the config.
  Loading only affects IDs present both now and when saved. Turn off all saves the previous choices first.
  Mod settings and career data are never part of a set.

## 8. Rules

- The switches are a view of the settings: the rows read the manager's state each time they are drawn, so a switch
  that the player flips shows its new value at once.
- No switch is persisted outside the config file. No mod is trusted with the switches: the front end writes them, and
  mods only see the result at the next start.
- A mod id in a switch is only ever a key in a list. It is not used as a path, a command or a name the game shows
  unescaped; the id comes from the mod's manifest, which the loader checked.

## 9. Tests

- `host::policy` (`libs/blackbox-modding`): `Except` allows every id but the listed ones.
- `settings/mods.rs`: the lists are read from and written to their own keys, the other keys are kept, a broken file is refused.
- `modding/manager.rs`: which list a switch edits in each mode, no duplicates, the rows of loaded and refused mods, a
  switch with no config folder changes nothing, a saved switch is read back at the next start.
- `modding/live_tests.rs`: which mods are switched at once (sets, their files and `roads/`); `modding/backends/replace_tests.rs`: that the switch and a setting do so.
- `modding/changes.rs`: which mod wins a file and what is the game's own; `devtools/mods_panel_tests.rs`: the panel.
- `frontend/mod_options_tests.rs`: the switch text and its restart note; the rows under their switch; no mods give no switches.
- `ui/mod_icon.rs` and `xtask/src/leak.rs`: the icon decodes to 128 by 128, and only the pinned file passes the media check.

## 10. Open questions

- Mods that ship a whole shared data file (the attribute database, the global pack) hide each other's changes: one copy is used. Overlaps
  shows it. Changing single records of such a file would let them stand side by side.
- A mod with a library, cars or files the game reads at start-up still needs a restart: the first needs the unload path a normal run avoids.

## Display names and optional career content

The Mods page accepts a short title in the existing mod table, including on disabled rows.
Without a title it uses the name and then the ID. Policy lists still contain IDs.
The two career switches are independent. Put each in its own content mod to switch
them separately after restart. See [career extensions](career-extensions.md).

```toml
[mod]
id = "example.rematch"
name = "Career rematch extension"
title = "Blacklist Rematches"
version = "1.0.0"

[api]
blackbox_modding = "0.1"

[games]
supported = ["nfsmw"]

[career]
blacklist_rematches = true
```

A garage extension uses `expanded_garage = true` in its career table.
