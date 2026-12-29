# Launcher

`nfsmw-launcher` is a window that gets a new player from a fresh download to playing, and looks after the mods. It is
optional: `nfsmw` starts without it and reads the same files.

Source: `crates/nfsmw-launcher`. What it shares with the game (mod switches, priorities, mod settings, other games, the
choices of the Settings page) is in `crates/nfsmw-config`. Disc images are read by `libs/disc-image`.

## Launcher language

Choose **EN** or **RU** in the top edge of the window, beside its buttons.
The window changes immediately and saves the choice as `language = "en"` or
`language = "ru"` in `launcher.toml`. Without a saved choice, the launcher
uses Russian when the first system locale is Russian and English otherwise.
The game's language has its own setting. Mod setting labels use the mod's
`lang/ru` entries when available and fall back to `lang/en`.

Bug reports and logs use English. Mod descriptions, release notes, vendor license
text, file names, and technical error details are shown as supplied by their source.

## Pages

- **Play**: what the game will start with, and the start button. When the game stops with an error, this page shows the
  end of its log, with buttons to copy it or open the folder.
- **Game files**: the copies of Most Wanted found on this PC and what each one lacks, a folder picker, and a copy from
  the player's own PC disc images. Below it the other games, which are optional; Carbon adds its city.
- **Settings**: split into three tabs beside the title: **General** (window, resolution, interface style, graphics
  preset, ray tracing, frame rate limit, vsync and where the game starts; a value set in the game that is not one of
  the choices is shown and kept), **Advanced graphics** (below), and **Profile & files** (Export, Import and the mods
  folder). The rest stays in the game.
- **Most Wanted 2012 mode**, on the Play page for a player who has the 2012 game or its mods: one switch that chooses the
  2012 value of the gameplay options of [nfsmw-2012-content](../mods/nfsmw-2012-content/README.md) and, on a second switch,
  [Fairhaven](../mods/fairhaven/README.md) as the free roam world. It only writes choices the game already has, and puts
  the content mod above the others in `[mods_priority]`, so that its trees and roads are the ones seen. What they were is kept as `mw2012_before` in `launcher.toml` and comes back when the mode is switched off. Both mods contain code,
  so the launcher asks for them and does not download them.
- **Palmont from Carbon**, on the Play page: a folder picker while Carbon is not known, then the switch for its city that
  **Game files** has too.
- **Mods**, **Author's preset**: opens the source the launcher comes with and marks every mod that is not installed yet.
- **Mods**, by category: the switch beside a category's name turns all its mods off at once. Pressed again it turns on those
  that were on before (`mods_category_off` in `launcher.toml`), or all of them if they were switched off one by one.
- **Mods** that read the files of another game carry its name, here and in the sources: orange with "Needs" while the
  launcher does not know a folder with that game, green once it does.
- **Mods**: see [mod-manager.md](specs/mod-manager.md) and [public mod sources](modding/sources.md).
- **Updates**: see below.
- **About** links to the GitHub project, contributors, credits and licenses.

First start has four steps. Choose your game and screen settings, then review **Other games** and
**Your mods**. Found games start ticked. Unticking one excludes its mods from setup selection
and keeps its folder. The Carbon tick also sets the Palmont map option. Mods are optional and
the launcher can still start the game when the list is unavailable.

**Your screen** and **Settings** both change the game's `ui_style`. **Original** keeps the 2005
interface and is the default. **Custom** uses the redesigned interface. **Remastered** can be chosen
in the game. The launcher shows that choice until you select another style. The launcher leaves mod themes and the HUD palette alone.

Everything works with the mouse, the keyboard (arrows, Tab, Enter, Escape; Page Up and Page Down change page) and a
controller (d-pad or stick, A, B, shoulder buttons).

On Windows, **Your screen** and **Settings** offer NVIDIA DLSS and NVIDIA Reflex on eligible
RTX systems. Direct3D 12 files are available by **Graphics system** in Advanced graphics.
Read the licence terms before choosing whether to download. You can play without either
download. See [optional graphics files](windows-releases.md#optional-graphics-files).

On a detected Radeon, Advanced graphics offers AMD Anti-Lag 2 in place of Reflex. Anti-Lag 2 is
part of AMD's driver and needs no files. FSR 4 needs AMD's DLLs, which the launcher offers to
[download](windows-releases.md#optional-graphics-files). Choosing FSR 4
or enabling Anti-Lag 2 keeps **Automatic** and launches the game under DirectX 12; from an explicit
Vulkan choice it switches the API to DirectX 12. Selecting Vulkan afterwards returns FSR 4 to Auto
and leaves Anti-Lag 2 inactive. Ray tracing works with either API on a compatible card. Enabling it
from OpenGL switches the graphics API to Auto.

## Reporting a bug

Choose **Report a bug** below the menu or beside **Try again** after a crash. Check the preview
for personal information. It lists system details, settings, enabled mods, the last exit code
and any sign of a crash. It keeps recent warnings, errors, startup details and the first few
game frames of a panic. The launcher filters paths, account and profile names, addresses and
credentials, but messages can still contain personal details. Review them before sharing.
**Copy raw log** on the crash screen skips this filter.

**Copy** and **Save to file** use the text in the preview. **Open GitHub** copies that text and
opens the project's bug form with the version and short system summary in the link. Paste the
report under **Diagnostics** and review the issue before you submit it. Nothing is uploaded
automatically. Issues are public. Keep game files, saves, crash dumps and raw logs private.

## Advanced graphics

The tab shows the settings that cost the most speed or depend on the screen and the graphics card, and the quality
choices of the game's own menu ([graphics-menu.md](graphics-menu.md)). All of it is in `crates/nfsmw-config/src/settings`:

- `advanced.rs` lists the single settings. An entry names the key in the config file (with a dot for a key inside a
  table), the choices, and another setting it needs, if any.
- `quality.rs` has the presets, the quality choices and ray tracing.
- `known.toml` says what the game does when the file is silent, and which values every quality choice stands for. It is
  written from the game's own code. After a change to a preset, a level or a default, write it again:

  ```sh
  NFSMW_WRITE_KNOWN=1 cargo test -p nfsmw known_toml
  ```

The tests `settings::launcher_tests` and `settings::known_tests` of the game check that it reads every choice, that a
choice in the launcher gives the same settings as the one in the game, and that `known.toml` is up to date.

## New and existing profiles

A profile without settings has the standard look. The first setting the launcher saves in it also writes
`graphics_look = 2`, as the game does, so the look stays. The game reads the tables `appearance` and `detail` whole, from
the file or from the look. So the first change inside such a table copies the rest of the look's table into the file.

A profile from before the look keeps the picture it had: the launcher adds no mark and writes only what the player changes.
For such a profile `BUILD.json` or `launcher.toml` can ask for ray tracing at each start (below). That ends when the
player chooses what to trace in the launcher; from then on the settings file says it.

## Auto

Upscaler and Upscale quality have the choice Auto. Only a running game knows what the graphics card can do and how big the
picture is, so it writes what it took to `auto-upscaling.toml` beside the config file, and the launcher shows that: *Auto
(DLSS)*. Before the first run it says only *Auto*.

## Export and import

Export writes one TOML file with the game's settings and the ray tracing choice. What is about the PC or its owner stays
out: game folders, everything about mods and online play, the monitor, the language, names, and any value that looks like
a path (`settings::shared` in `nfsmw-config`).

An import checks the whole file first: its size, that it is ours, its version, and that known settings have values of
the right kind. It says how many settings change and asks. The same filter runs again, so a file from someone else can
never switch on a mod or point the game at a folder. The config file is first copied to `config.before-import-1.toml`
(or the next free number) beside it, and "Undo the import" puts that copy back until the launcher closes.

## Files

| What | Where |
|---|---|
| The game's settings, mod switches and priorities | the game's `config.toml` ([setup.md](setup.md)) |
| The launcher's own choices: mods folder, ray tracing, update source | `launcher.toml` beside it |
| Mods | `mods` beside the config file, or the folder chosen under Settings |

Every save changes only its own keys and leaves the rest of the file as it was. A config file that does not read as TOML
is never written.

`BLACKBOX_PROFILE_DIR` moves the profile for the launcher and the game alike.

## Disc images

The launcher reads ISO 9660 images (with Joliet names) and copies the game's files to a new folder. It takes the images
of all discs at once. It reads only files a player can see on the disc, opens no copy protection, and changes nothing in
the registry. It is tested with synthetic PC images. The PC installer refuses console discs.

### Optional Xbox 360 imports

Choose the PC game first. Open **Game files → Manage Xbox imports** and choose or drop your own
Most Wanted (2005) Xbox 360 USA ISO. Import each part separately. The launcher reads the image in place.
It needs no external converter.

| Part | Contents | Space | Approximate time |
|---|---|---:|---:|
| Car vinyls | 43 PC-compatible vinyl packs with 1,024 × 1,024 images and masks | 1.15 GB | 1–3 minutes |
| World and sky | 72 DDS files and the PC sky pack with eight larger images | 41 MB | A few seconds |
| Movies | 27 films at 720p and five tutorials at 576p | 1.17 GB | A few seconds on SSD |

Cancel discards the unfinished part. Each complete part appears in **Mods**. If your profile allows only
selected mods, turn it on there. Remove a part from either page without the ISO. All three mods start at
priority −100 so a higher-priority mod supplying the same file or texture keeps it. In particular a
replacement world stream can take precedence over all its Xbox textures. See [texture packs](texture-packs.md).

On Windows, [movies](formats/video.md) use the disc picture with English NTSC PC timing and subtitles.
**Audio → Movie Surround** defaults to **Automatic**. On a Windows 5.1 or 7.1 speaker output, 26 films
can use the disc's 5.1 soundtrack. Headphones, stereo and the other six movies keep the PC soundtrack.
Choose **Off** to keep PC stereo if the receiver reports more speakers than are connected.

Any mod supplying a replacement PC movie wins for that film. Other PC languages, missing codecs,
damaged imports and systems without Windows Media Foundation use the PC movie.

The mods are for personal use only. The packager rejects their IDs, local license or private marker.
See [disc and texture formats](formats/xbox-art.md) for edition checks and the selection rules.

## Updates

Windows packages follow **47PADO47/nfs-mw**, branch **main**. Press **Check for updates** on Play
or enable the check at startup under Updates. The public GitHub API receives the repository, branch,
installed revision and client name. Play shows the latest changes. Updates shows the longer list.
Branch changes can appear before there is a new download.

**Update** appears for a newer published Windows package. It downloads the game and launcher together,
checks the archive and each file, keeps the previous version and restarts the launcher. Close the game
first. **Go back to version …** under Updates restores the previous package without a download.
These actions leave your settings, saves and mods alone. See [Windows releases](windows-releases.md).

The release version and revision come from `release.json`. A separate `BUILD.json` can override where
a local build looks:

```json
{
  "revision": "0123abcd...",
  "update": { "repository": "owner/name", "follow": "main" },
  "launcher": { "mods_dir": "mods", "ray_tracing": true, "profile_dir": "../profile" }
}
```

`launcher` is optional too: a mods folder that comes with the build, and whether to ask for ray tracing for a profile from before the
standard look. The player's own choices
win, and are the only ones saved. `profile_dir` is for a set of builds that share one profile: when that folder exists and
`BLACKBOX_PROFILE_DIR` is not set, the launcher starts itself again with it, so the program can be opened directly.

On local builds without a release manifest, `follow` can name a branch or `releases` for the newest
published release. Those settings only control the change history. Windows release packages always
use **47PADO47/nfs-mw** and **main**, even if a local build saved other preferences.

## Pictures for checking the look

```sh
nfsmw-launcher --shot out.png --page mods --size 1920x1080
```

draws one page, saves it and exits. `--click 520,430` presses a place in the window first, and can be repeated. `--pick path` answers
the file dialogs. The window stays off the
screen; a game started this way does too, and makes no sound.

## Icon

`src/icon.rs` draws the icon. The window uses it directly, and `build.rs` writes it into the program for Windows, so the
repository holds no picture of it.
