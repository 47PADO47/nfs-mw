# Custom HUD: development scenarios, screenshots and measurements

Deterministic HUD states for checking the Custom HUD by eye and in screenshots before every gameplay system is in
reach, and the measurements the stack owes. Built in PR 12 (it depends only on PRs 3a, 3b and 4, and may land right
after PR 5). Index: [README.md](README.md).

## 1. `--hud-scenario`

A hidden command-line value, `--hud-scenario <name>`, next to the existing hidden `--hud-demo`
(`crates/nfsmw/src/cli/hud_demo.rs`), which it extends rather than duplicating: both build a `HudState`; the scenario
also builds the `HudEvent`s and a notification queue state, and pins the elapsed time.

- **Never on the production path.** The value is hidden from `--help`, only parsed by the CLI, and only read by the
  devtools that build the fixture. Without it nothing changes.
- **Labelled.** A fixture frame draws a small `SCENARIO: <name>` label in the top-left safe-area corner, so a
  screenshot of fixture data cannot be mistaken for gameplay.
- **Deterministic.** Fixed values and a fixed clock: the same scenario gives the same frame.

| Name | What it sets up |
|---|---|
| `free-roam` | cruising at 128 km/h in 4th, nitrous half full, no race, no pursuit, map Centered, one discovery chip |
| `race-intro` | a 3-lap circuit, 5 opponents, the intro card and countdown step 3; the revs stand under, in and over the band of a perfect start, 240 frames each |
| `racing` | place 2 of 6, lap 2 of 3, progress 0.55, 4.2 km left, rival gap 1.42 s ahead at checkpoint 7 |
| `race-results` | a finished race handing off to the results screens |
| `drag` | a drag race: the revs climb through each gear's window, every kind of shift in turn |
| `pursuit-active` | heat 3, 2:14 in, two sighted cops, the helicopter in sight, a roadblock reported |
| `search` | contact lost 3 s ago, last-known marks of two cops at different ages |
| `cooldown` | the cool-down meter at 0.4, hiding at 0.6 |
| `escape` | the escape card, 4:05, bounty earned |
| `milestones` | `pursuit-active` with four milestones on the board: one rises, then is reached |
| `takedown` | `pursuit-active` with cop cars wrecked: one alone at 1 s, then three in a row (x1, x2, x3) from 5 s, every 12 s |
| `backup` | `pursuit-active` with backup called for in 14 s at 1 s: the countdown, its last ten seconds and its arrival, every 19 s |
| `race-chase` | `racing` with the police in sight of the player, from 4 s with the cool-down, and from 8 s to 12 s without the race |
| `detector` | the police detector: nothing found, a cop far off, one at the side, one close by, a speed camera |
| `cop-nears` | the police detector with a cop that comes from 290 m on the left to right beside the car in 9 s |
| `race-start` | the countdown, a perfect start, and two lines of the race, the second of which follows while the first is up |
| `speed-trap` | a speed trap race: a camera in the detector, then three driven past, two of them close together |
| `camera-miss` | free roam: a speed camera passed too slowly |
| `letter` | free roam: a message arrives on the phone, for 6 s of every 8 s |
| `speedbreaker` | `pursuit-active` with the Speedbreaker used from 2 s to 8 s of every 10 s |
| `charges` | `pursuit-active` over 13 s: the nitrous burns from 1 s to 3.5 s and refills from 5 s to 9 s, the Speedbreaker fills from nothing, the heat goes up a level at 7 s |
| `busted` | the police camera of an arrest, with a flash |
| `message-card` | a race's "Six days later" card |
| `critical-damage` | rear-left tyre blown, front-right punctured with 12 s left, heavy body damage |
| `notify-preempt` | three Medium notifications visible, then a Critical arrives and displaces the oldest |
| `map-compact` | free roam with a GPS route and two turns ahead, a shop and a discovered race, map Compact |
| `map-centered` | the same with the map Centered |
| `map-expanded` | the same with the map Expanded |

The fixtures are synthetic numbers chosen to exercise the layout; no game data is copied into them.

## 2. The screenshot matrix

`tools/hud_shots.ps1` and `tools/hud_shots.sh` render every scenario offscreen and muted:

```text
nfsmw play --ui-style custom --hud-scenario <name> --screenshot <out> --muted
```

- **Resolutions:** 1280×720 (16:9), 2560×1080 (21:9), 5120×1440 (32:9).
- **Plus** a high-contrast pass (`--exec "set custom_hud.high_contrast on"`) at 1280×720, and one pass per colour-vision
  palette at 1280×720.
- Output goes to a temporary folder the script prints; nothing is written into the repository.
- The scripts **never take focus**: every run is offscreen (`--screenshot`), muted, and waits for the process, not for
  a window.
- The `.ps1` and `.sh` file types are checked against the `.gitignore` whitelist in PR 12.

## 3. Runtime checks (by the supervisor, offscreen and muted)

- `nfsmw play --ui-style custom --screenshot … --muted`.
- `view-world --drive … --exec "pursuit 3"` for the pursuit layout on real state.
- `--exec "race start <race>"` for the race layout.
- `view-screen … --options --category hud` for the HUD options page.
- Original and Remastered look identical before and after the stack (`compose_tests` and a screenshot diff).
- Restarting a race does not duplicate panels; the map keys do not move the car (a drive script plus the mapped key).

## 4. Measurements owed

Every number below is **to be measured** with the existing bench (`--bench-seconds`, `--offscreen`, `--muted`,
`--no-vsync`) and recorded here by the PR named. No improvement or cost is claimed before it is measured.

| Case | Owner | p50 | p99 |
|---|---|---|---|
| Original HUD, idle | PR 12 | to be measured | to be measured |
| Custom HUD, idle | PR 12 | to be measured | to be measured |
| Original HUD, driving | PR 12 | to be measured | to be measured |
| Custom HUD, driving | PR 12 | to be measured | to be measured |
| Custom, map off against centered, driving | PR 7b | to be measured | to be measured |
| Custom, 6 world markers on screen | PR 9 | to be measured | to be measured |

The map's own numbers are also in [map.md](map.md) section 9.
