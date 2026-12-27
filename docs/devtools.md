# Developer tools

One frame holds every developer panel. It stands at the left of the screen, so the game stays in view beside it. The panels are its
tabs, each panel's pages are listed at its left, and every row has its name at the left and its control at the right.

| Panel | Key | What is in it |
|---|---|---|
| **Home** | F7, L3 + R3 | what is changed most: the time and the weather, the view, police, traffic, endless nitrous, repair, free camera, overlays; and the way to every panel |
| **World** | F5 | weather, camera, places, traffic, police, cars to put on the road, testing, overlays ([extra-options.md](extra-options.md)) |
| **Cars** | F6 | the car to drive, the exhaust flames every car shares ([garage-overlay.md](garage-overlay.md)) |
| **Graphics** | F8 | everything about the picture ([graphics-lab.md](graphics-lab.md)) |
| **Vehicle** | F11 | parts, paint, performance, tuning, lamps, setups, rider gear ([devtools-vehicle.md](devtools-vehicle.md)) |
| **Mods** | F3 | every mod: its switch, its settings, what it needs and changes, which mod wins an overlap; where other games are |
| **Console** | F12 | every command, with its usage as it is typed |

F9 starts and stops a performance trace, F10 marks a moment in it ([profiling.md](profiling.md)), F4 hides the interface for a picture.

## Using a panel

| Keyboard and mouse | Controller | |
|---|---|---|
| ↑ ↓ | D-pad or left stick | walk the rows |
| ← → | the same | change the value; held, it goes faster |
| Enter, click | A | press, switch, open the list behind `‹ value ›`; on a slider, Enter types a number |
| Backspace, `↺` | X | put the default back |
| Ctrl + ↑ ↓ | LB, RB | the previous and next page |
| Ctrl + ← → | LT, RT | the previous and next panel |
| Ctrl + F | | search the panel: rows of every page, by name or by what they do |
| Escape | B | close a list, leave a field or a search, go back from a mod to the list, else close the panel |
| wheel | right stick | scroll |
| | hold Y | see the game behind the panel |

What a row does is said at the bottom while the row is under the pointer or in focus. A row that cannot be used is grey, and there it says
why. An accent-coloured `↺` beside a control means the value is not the default. The right edge of the panel drags to another width; a
double click puts the first one back.

**Changed**, under a panel's own pages, lists every row of the panel that is not at its default, each with its `↺`. A row that was put back
stays until the page is left, so it can be changed again.

**The game does not read the controller while a panel is up**, and the mouse is free. L3 + R3 is read from the controller directly, so it
works whatever is rebound, and it closes whatever is open. A shop's own transaction owns its input and is never touched by these tools.
The controller cannot type: names and console lines need a keyboard.

## Quick settings

Home has the rows that are changed most often, the same ones as in World. *By day* and *By night* set the hour, the clouds and the rain in one
press; the rows under them change one of these. *By night* turns on Day/night cycle (Graphics, Sky) when it is off, or it would stay dusk.
Weather that is picked in a panel shows at once, wet roads included, also while the panel holds the world still.

## Mods

F3, unless F3 was chosen as the key that hides the interface. What each page shows is in [mod-manager.md](specs/mod-manager.md), section 5. A
switch says at the bottom whether it takes effect at once or at the next start.

## Overlays

World → Overlays (and Home for the first two). Where each stands, what it says and how large everything is drawn are kept in
`devtools.toml` beside `config.toml`.

- **Performance**: Small is the frame rate; Detailed adds the frame-time graph with the slowest frames, the CPU and GPU times and the memory. Beside an
  open panel it moves down, clear of the pursuit bar.
- **Shot info**: one line that holds the picture, below.
- **Car readout**: the car and its place, or also its speed, gear and what the driving model does. The place is left out while Shot info says it. It stands clear of the HUD: at the top left under the performance card in the
  Custom look, whose own column moves down for it, and at the left edge between the infractions and the minimap in the other two. Short notices
  (testing options are on, the trace recorder, a testing heat) stand in the same place and fade after a few seconds; a recording's stays.

The panels and overlays grow with the height of the picture, so they read as well at 3840x2160 as at 1920x1080. *Panel size* multiplies that.

## A picture that can be taken again

*Shot info* writes the view on screen as one line, and that line is a console command:

```
shot cam=-1204.31,877.02,41.90,132.50,-6.20,55.00 car=BMWM3GTR at=-1210.40,881.75,310.00 time=18.00 clouds=0.40 rain=0.00 wet=0.00
```

| Part | What it is |
|---|---|
| `cam` | x, y, z, heading, pitch (degrees), vertical field of view |
| `car` | the car's folder |
| `at` | where the car stands: x, y, heading |
| `time`, `clouds`, `rain`, `wet` | the hour (0 to 24), and the weather from 0 to 1 |

Read it from a screenshot, or copy it with *This view → Copy* or the `shot` command, and paste it in the console: the car, its place, the
time, the weather and the camera all come back, and the console waits for the world to load between the steps. A part left out stays as it is.
It stays on screen when F4 hides the interface, unless *Stays when hidden* is off. In a scripted run:

```sh
nfsmw view-world --muted --wait-for-load --exec "shot cam=... car=... at=... time=18" --screenshot again.png --screenshot-delay 8
```

`screenshot [file]` (*This view → Picture* on Home) takes a picture without the panels; `screenshot [file] all` leaves them in. The line is
also kept inside the file, as the PNG text `Description`, whether or not it was on screen: `shot picture-3.png` goes back to that picture.
A bare name goes in the `screenshots` folder next to the logs. The console lines that follow wait until the picture is taken, so one start of
the game can take many:

```sh
nfsmw view-world --muted --bench-seconds 600 --offscreen --exec "wait ready" --exec "screenshot out/day.png" --exec "time night" --exec "wait 2" \
  --exec "screenshot out/night.png" --exec quit
```

`time` is there only while the clock decides the hour, not with the original's slow sun cycle. The traffic, and the moment of anything that
moves, are not part of the line.

## Console

`help` lists every command and `help <word>` the ones that match; Tab completes names and arguments (cars, settings, choices). Short ones for
what is done often:

| Command | What it does |
|---|---|
| `shot [parts]` | says this view, or goes back to one |
| `screenshot [file] [all]` | takes a picture, without or with the panels |
| `shot <file.png>` | goes back to the view of a picture |
| `spawn <car> [metres] [parked\|oncoming] [colour]` | puts a car on the road ahead, or parks it there; a colour is `red`, `blue`, … or `#RRGGBB`; a police car that drives joins a running pursuit |
| `traffic hold`, `traffic hold off` | stops the cars put there by name, or lets them drive |
| `traffic remove [all]` | takes the last of them away, or all |
| `time <0-24\|dawn\|noon\|dusk\|night>` | the hour |
| `weather <clear\|cloudy\|rain\|location>` | clouds, rain and wet roads together |
| `heat <1-10\|off>` | holds the pursuit heat |
| `tp <x> <y> [heading]` | the car to the nearest road, or with a heading exactly there |
| `mods who <name>` | which mods change a file, model or texture, and whose is used; `mods <id>` tells about one mod |
| `mods <id> on` | switches a mod on or off; `mods <id> <setting> <value>` changes one of its settings |
| `devtools <panel> [page]` | opens a panel on a page: `devtools lab shadows`, `devtools extra police`, `devtools mods <a mod>` |
| `devtools press <button>` | presses a controller button once: `up down left right a b x lb rb lt rt` |

## Where the code is

| What | Where (`crates/nfsmw/src/devtools/`) |
|---|---|
| The widgets every panel is made of | `kit/` (`shell.rs` the frame, `row.rs` a row, `controls.rs`, `pick.rs`, `buttons.rs`, `list.rs`, `colour.rs`, `changed.rs`) |
| Which panel is up, and the keys | `panels.rs`, `show.rs`, `ui_gate.rs` |
| Home, World | `menu.rs`, `world_panel/` (`quick.rs`: its rows on Home), `graphics_lab/quick_weather.rs` |
| Mods | `mods_panel.rs`; what it shows comes from `../modding/` (`manager.rs`, `changes.rs`, `other_games.rs`) |
| Graphics, Vehicle, Console | `graphics_lab/`, `vehicle/`, `console/`; the Cars panel is `../garage/view.rs` |
| The overlays, the shot line, the preferences | `overlay.rs`, `shot.rs`, `picture.rs`, `prefs.rs` |
| The controller | `pad_nav/` (`state.rs` is the logic as plain data, `system.rs` reads the pads) |

A new option is one line in its page: `kit::toggle(ui, "Name", &mut value, default, "What it does.")`. Focus, controller, search, help, the way
back to the default and the look come with it. Keep the name to a few words and the help to what the name does not say. Tests drive a page by
what is written on it (`kit/driver.rs`).
