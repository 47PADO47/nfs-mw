# Sharing content mods

Open **Mods → Sources** to see the selected repository. New profiles start with
[meneerprins/nfs-mw-mods](https://github.com/meneerprins/nfs-mw-mods). Existing profiles keep their
previous repository selected and get the default alongside it. **Saved** switches sources.
**Remove** forgets the selected source until you add it again. It leaves installed mods alone.
Paste a GitHub repository link to add it, or type the link and press **Add**. **Refresh** reloads the list.

The launcher reads the default list in the background during first-start setup. On later starts it
waits until you open Sources. Selecting a mod loads its preview. No mod is marked or installed
automatically. Private repositories are unavailable because the launcher never uses an account
or token. You can play offline. The game makes no requests for mod sources.

In setup, **Other games** controls which mods can be marked on **Your mods**. Carbon also sets the
existing Palmont map option. Going back to untick a game clears marks that need it. Setup leaves
the folders available to installed mods. **Install and play** opens the review and starts the game
after a successful batch. You can also play without installing, including after a cancellation or error.

On any mod page, click the preview or focus it and press Enter or A to enlarge it. Use Left and
Right for more pictures. Click, press Escape or press B to close it. Installed mods can include
extra pictures beside the manifest, for example `preview-2.jpg` and `preview-3.png`.

Search by name, description, ID or author and filter by category or installation status. Select a row
to see its details. Mark its checkbox to install it. Changing the filters keeps your marks.
Select all marks the visible choices and skips current or newer copies, code, conflicts and mods
that need another game you have not set up. Outside first-start setup you can still mark a mod by
hand before setting up that game. Use Select all again to clear visible marks. A mod needed by another stays marked.

Review the whole selection once. Even when you mark just one mod, the launcher includes its
missing requirements and installs them first. Cancel keeps completed installations. A failed package leaves its dependents uninstalled
and lets unrelated packages continue. The unfinished mods stay marked for a retry.

For a local folder or ZIP, **Add with requirements** looks up missing packages in your saved
sources and asks you to review them. It adds your local copy after those downloads succeed.
**Add this mod only** lets you handle dependencies yourself.

In **Installed mods**, a missing requirement offers **Install it** when a matching package is
known from a saved source. Otherwise **Find in sources** checks your saved sources. Both actions
open Sources and check the current listing before review. No installation starts without confirmation.

The listing identifies what is installed, updates, requirements and conflicts. The switch next to a
conflict lets you turn off an older copy without removing it. An install requires confirmation, including
the source and version of any copy it would replace. When a different ID has the same title and
explicitly conflicts with one installed copy, the launcher keeps the old folder and its settings, switches
it off and gives the new copy the same on/off choice. The package must confirm the title and
conflict before the launcher changes either switch. Other conflicts must be resolved separately.

The installed folder records its repository in
`.nfsmw-source`. That marker is informational. A local package can supply its own files, so only
install mods from people you trust.

## Prepare a repository

Use Python 3.11 or newer. Put one ready-to-share mod per folder under the input directory.
Use only files you have permission to share. Review every file for game assets, personal data and
private settings. The tool refuses known whole-game containers, links and program code. It cannot
establish ownership or identify all game assets.

Each mod needs `name`, `id`, `version`, `description`, `authors` (an array), `license` in its
`[mod]` table and a [category](../specs/mod-requirements.md) under `[manager]`.
A preview.png or preview.jpg beside mod.toml can be up to 4 MiB.

```sh
python tools/package_mods.py ready new-output --release v1.0.0
```

The output must be new and outside the input. The tool only writes local files.
Put mods.json and previews/ at the repository root. Attach the ZIPs from packages/ to the
release with that tag. For small tests omit `--release` and include packages/ at the repository
root alongside the index. Use a new version for each changed mod.

## Try a list before publishing it

Start the launcher with the environment variable `NFSMW_MOD_SOURCE_FOLDER` set to a folder that holds
`mods.json`, the previews and the packages. Every repository link is then read from that folder instead
of GitHub, with the same size, hash and content checks. Use `package` paths, as release assets are not
available locally.

## Index format 1

The root JSON object has integer `format` equal to 1 and an array `mods` with at most 500 entries.
Each entry has the following fields.

| Field | Meaning |
| --- | --- |
| id, name, version, category, authors, license, description | The mod metadata. The title can stand in for the name. |
| dependencies, conflicts | Optional maps from mod IDs to semantic version requirements. |
| installs, requires, min_game | Optional requirements from the manifest. |
| size, sha256 | Exact ZIP length in bytes and 64 hexadecimal digits for its SHA-256. |
| package | A relative ZIP path in the repository. |
| release | Instead of package, an object like `{"tag":"v1.0.0","asset":"example.trees.zip"}`. |
| preview | Optional relative path to a PNG or JPEG in the repository. |
| previews | Optional array of up to 16 additional picture paths, in display order. |
| code | Optional boolean. When true the launcher only offers manual installation. |

Refresh resolves the default branch once and reads the index, preview and repository packages at
that commit. Release downloads can redirect once to GitHub's release asset host. The launcher
checks the size and hash before opening a package. A checksum supplied by a repository cannot
protect against a malicious publisher controlling both the listing and the files.

Limits are 2 MiB for mods.json, 512 MiB per ZIP, 10,000 entries and 1 GiB expanded.
Each package holds exactly one mod folder. An ID or version mismatch, unsafe path, link,
encrypted file, native library declaration or executable content stops installation.
Backups and recovery follow [the local import rules](../specs/mod-manager.md).
