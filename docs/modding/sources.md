# Sharing content mods

Under Mods, open Sources, paste a public repository link such as `https://github.com/owner/repository`
and press Refresh. The launcher remembers the last working link. It contacts the repository only on
Refresh, when loading the selected mod's preview or during a confirmed installation. It never uses an account or token. The game makes
no requests for mod sources.

Search by name, description, ID or author and filter by category or installation status. Select a row
to see its details. Mark its checkbox to install it. Changing the filters keeps your marks.
Select all marks the visible choices and skips current or newer copies, code, conflicts and mods
that need another game you have not set up. You can still mark a mod by hand before setting up
that game. Use Select all again to clear visible marks. A mod needed by another stays marked.

Review the whole selection once, including any required mods the launcher adds. It installs those
first. Cancel keeps completed installations. A failed package leaves its dependents uninstalled
and lets unrelated packages continue. The unfinished mods stay marked for a retry.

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
| code | Optional boolean. When true the launcher only offers manual installation. |

Refresh resolves the default branch once and reads the index, preview and repository packages at
that commit. Release downloads can redirect once to GitHub's release asset host. The launcher
checks the size and hash before opening a package. A checksum supplied by a repository cannot
protect against a malicious publisher controlling both the listing and the files.

Limits are 2 MiB for mods.json, 512 MiB per ZIP, 10,000 entries and 1 GiB expanded.
Each package holds exactly one mod folder. An ID or version mismatch, unsafe path, link,
encrypted file, native library declaration or executable content stops installation.
Backups and recovery follow [the local import rules](../specs/mod-manager.md).
