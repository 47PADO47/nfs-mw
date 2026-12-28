# nfs-mw

A Rust rewrite of **Need for Speed: Most Wanted (2005)**. It reads the cars, city, music and movies
from **your own PC installation** (v1.3 or Black Edition). No game files are included.

You can start a career, work your way up the Blacklist, customize cars, race, escape the police
and explore Rockport in free roam. Quick Race and the Challenge Series are playable too.
The rewrite is still in development. Some events, cutscenes and menu transitions differ from the original.

## Quick start

1. Keep the launcher and the game in the same folder. If you have the source, [build both](#build-and-check) first.
2. Open `nfsmw-launcher.exe` on Windows or `nfsmw-launcher` on Linux.
3. Under **Your game**, select the folder containing `speed.exe`. The launcher checks for missing files.
   You can change the folder later under **Game files**.
4. Choose your screen settings, skip any extras you don't need and select **Play**.

You can also run `nfsmw setup` in a terminal, then start `nfsmw` directly.
See [setup](docs/setup.md) and [command-line options](docs/command-line.md).

## Settings and saves

Use **Options** for [controls](docs/controller-settings.md), audio, [graphics](docs/graphics-menu.md)
and the Original, Custom or Remastered interface. Press **F8** for more graphics settings.

| Platform | Default settings and save folder |
| --- | --- |
| Windows | `%APPDATA%\nfsmw\config\` |
| Linux | `$XDG_CONFIG_HOME/nfsmw/` or `~/.config/nfsmw/` |

The game keeps settings in `config.toml`, career profiles in `career/` and save slots in `saves/`.
Back up the whole folder to keep your progress, garage and settings together.
The game can load original PC profiles. It writes your progress to its own folder.

## Mods and optional games

No mods are required. Use **Mods** in the [launcher](docs/launcher.md) to install, enable and reorder mods.
The default location is `mods/` inside the settings folder. Native plugins run with your permissions,
so install only ones you trust. To troubleshoot, run `nfsmw play --no-mods`.

- With your own PC copy of **Carbon**, you can [drive to Palmont](docs/specs/carbon-world.md)
  and enter [races and duels](docs/specs/palmont-progress.md).
- With your own **Most Wanted (2005) US Xbox 360 disc image**, you can
  [import vinyls, scenery textures and movies](docs/launcher.md#optional-xbox-360-imports) for personal use.
  You still need the PC game.

See the [modding guide](docs/modding/README.md) and the [2012 car mod](mods/nfsmw-2012-content/README.md).

## Build and check

Install Rust through [rustup](https://rustup.rs/). The repository selects its toolchain and components
in [rust-toolchain.toml](rust-toolchain.toml). On Ubuntu, install `libudev-dev`, `libasound2-dev` and
`pkg-config`. From the repository root, build the native renderer and launcher together.

```sh
cargo build --locked --release -p nfsmw -p nfsmw-launcher --no-default-features --features nfsmw/mimalloc,nfsmw/multiplayer,nfsmw/native-dlss
```

Open the launcher in `target/release/`. [DLSS](docs/native-dlss.md) needs the optional Streamline SDK
at build time and its runtime files on Windows.

For a focused check, run the repository guards and the tests for the package you changed.

```sh
cargo xtask check
cargo test -p nfsmw-config
```

[Development setup](docs/development.md) · [Contributing](CONTRIBUTING.md) ·
[Architecture](docs/architecture.md) · [Documentation index](docs/README.md)

## Credits and license
Remake by [47PADO47](https://github.com/47PADO47), [meneerprins](https://github.com/meneerprins) and [everyone who contributed](https://github.com/47PADO47/nfs-mw/graphs/contributors).

NVIDIA DLSS and NVIDIA Reflex via NVIDIA Streamline. On Windows, the launcher can download the
optional files directly from NVIDIA after you accept the licenses. See
[Windows releases](docs/windows-releases.md) for terms and notices.

The code is available under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE), at your option.
See [NOTICE](NOTICE) for third-party credits and [licensing](docs/licensing.md) for asset and source rules.

*Need for Speed* and *Most Wanted* are trademarks of Electronic Arts Inc.
This project is not affiliated with or endorsed by Electronic Arts.
