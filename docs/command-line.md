# Running nfsmw from a terminal

Run these commands from the folder containing the game executable. Use `.\nfsmw.exe` in PowerShell
or `./nfsmw` on Linux if the program isn't on your search path. For a build from source, that folder is
`target/release/`. Run `nfsmw --help` for the full list and `nfsmw play --help` for game options.

## Starting the game

| Command | What it does |
| --- | --- |
| `nfsmw setup` | Choose the game folder and window mode. See [first-time setup](setup.md). |
| `nfsmw check-install` | Show the install it found and check the required files. |
| `nfsmw` or `nfsmw play` | Start the game using the saved startup settings. |
| `nfsmw play --skip-boot` | Go straight to the main menu, skipping the profile prompt as well. |
| `nfsmw play --drive` | Start in free roam. |
| `nfsmw play --no-mods` | Skip all mods for this run. |
| `nfsmw play --mods-dir PATH` | Search a second folder in addition to the profile's mods folder. |
| `nfsmw keys` | List keyboard, mouse and controller bindings. |

To use a different installation for one run, put `--game-dir PATH` before the command.
See [how the game finds an install](architecture.md#finding-the-install).

## Viewers

| Command | What it does |
| --- | --- |
| `nfsmw list-cars` | List car folder names. |
| `nfsmw view-car BMWM3GTR` | Inspect an assembled car. Drag to rotate and scroll to zoom. Try `--lod A`, `--preset NAME` or `--all-parts`. |
| `nfsmw asset-viewer` | Browse cars in a searchable list. |
| `nfsmw view-assets` | Browse scenery models. |
| `nfsmw list-screens` | List the original menu packages. |
| `nfsmw view-screen MainMenu.fng` | Open one screen. Use `--options`, `--category audio` or `--pause` for the corresponding menu context. |
| `nfsmw view-world` | Fly through Rockport. Use WASD and the mouse, Shift to move faster and Esc to release the cursor. |
| `nfsmw view-world --drive BMWM3GTR` | Drive a car in the world viewer. Use `--at X,Y` to choose a starting point. |

The world viewer also accepts `--height`, `--heading`, `--pitch` and `--fog-distance`.
For a picture, add `--screenshot out.png`. In the world viewer, add `--wait-for-load` to wait for nearby scenery.

## Display and developer tools

| Option | What it changes |
| --- | --- |
| `--backend auto`, `vulkan`, `dx12` or `gl` | [Graphics API](architecture.md#graphics-backends) |
| `--window-mode windowed`, `borderless` or `exclusive` | [Window mode](window-modes.md). Alt+Enter toggles fullscreen. |
| `--monitor primary` and `--resolution 1920x1080` | Screen and resolution |
| `--max-fps 60` or `--max-fps unlocked` | Frame rate limit. Use `--no-vsync` to turn off VSync. |
| `--reflections high` | [Car reflections](specs/car-reflections.md) |
| `--no-tire-smoke` and `--no-skid-marks` | [Tire effects](tire-effects.md) |

Press **F12** to open the console. Type `help` for commands, use Tab to complete a name and use Up or Down
for history. Esc or F12 closes it. See [developer tools](devtools.md) for the other panels.

## LAN play

A build with the `multiplayer` feature can host and join through the [LAN menu](specs/multiplayer/frontend.md).
To host from a terminal, run `nfsmw --host`. Other players can run `nfsmw --discover` to find the server.
See [LAN command-line switches](specs/multiplayer/game-wiring.md#2-command-line) for joining, ports and dedicated servers.
