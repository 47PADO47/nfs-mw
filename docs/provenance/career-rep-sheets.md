# Provenance: the reputation sheets and the saved Blacklist progress

Method and addresses for [career-rep-sheets.md](../specs/career-rep-sheets.md). Image base `0x00400000`; program
`/speed.exe` through the Ghidra MCP (read only); the packages with `nfsmw dump-screen`; the data with a throwaway real-install
test of `nfsmw-data`.

## Race sheet fill `FUN_00547E30` **[exe]**

Decompiled this pass. After a reset of the page (`FUN_00593880`) it fills the row list in one of two modes, chosen by the byte
`+0x1B5` of the page:

- clear: for every bin from the career's stage byte (`*(DAT_0091CF90 + 0x10) + 0xB0`) up to the highest bin (`FUN_005DC950`),
  `FUN_005E3980` gets the bin, then for each event index `FUN_00601060(i)` gives the event key, `FUN_005FB710` the race, and
  when `FUN_0051F120` accepts it a row is added (`FUN_0045D3A0`, `FUN_00588250`) with its byte `+0x16` (done) set to 0;
- set: the same for the viewed bin `DAT_0091CA3C` only, and the byte `+0x17` is set to 1 when `FUN_005DCA70(key, 2)` says the
  record has flag 2.

It then stores the name hash `0x9BA78BA2` (the track name string) at `+0x54` and, with a map object present, calls
`FUN_00546400`, which stores the map settings and loads `TRACKS\L2RA\TrackMaps.bin` (once) through `FUN_00508B10`. That is
where the city map pictures `TRACK_MAP_<event>` come from; the rewrite reads them with the track select's loader.
The handler `0x00551530` has no function in Ghidra (`get_functions` fails there), as with the other handlers of the
registry.

## Milestones and bounty map **[exe]**

Read through the Ghidra MCP this pass. Program identity checked: SHA-256
`80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`, the unmodded reference. The milestones fill
(`0x00552440`) calls the row's map routine `0x005481C0`; the bounty fill (`0x005529F0`) calls the twin `0x00548300`.
Both take the page's map object (`+0xE4`, built by `0x0055A280`) and the `TRACK_MAP` FEng object
(`+0xE8`, looked up in the constructors `0x0055A9A0` and `0x0055ACA0`), then:

- store the map settings with no event and no unlock index (`0x00546400`), so the texture name is `TRACK_MAP`
  (`0x00510AC0`, `0x0051DBC0`: event set gives `TRACK_MAP_<event>`, unlock index set gives `TRACK_MAP_UNLOCK_%d`);
- set the zoom to 1 and snap it, take the marker's map position and bearing (`0x005E44D0`), set the pan target to the
  position and the zoom target to 0.27 (`0x3E8A3D71`); the zoom is the side of the view, as `ZoomToTrack` (`0x00510D30`)
  sets it to the bounds' extent and `PanToTrack` (`0x00510DA0`) the pan to their centre;
- turn the group `0xAF51DD73` about z by the bearing (`0x00514E20`, degrees to radians).

`0x005E44D0` reads the marker's `Position` (`0x9F743A0E`) and `Rotation` (`0x5A6A57C6`), places the position with track
2000's calibration (`0x00567510`, the formula of `Calibration::to_map`), turns (0, 0, 1) by the rotation and takes
`bATan(-x, z)` (`0x0045DED0`, `atan2` of its second argument over its first) in 1/65536 turns, as degrees.

`nfsmw dump-screen`: in both packages the picture `0x0F365871` is a multi image at (139, 90), 290 wide, drawn with
`BasePoly.tga` until a texture is set; the pin group is at (139, 90) (milestones) and (139, 87) (bounty).

## Packages **[verified]**

`nfsmw dump-screen` of the three packages: the same counter, map, scroll arrow and icon grid objects; the race sheet's detail
panel is the group `0xCAA242D8` (kind `0x9BA78BA2`, track `0x0F2CD475`, best time `0x8FD41BB4`, cash `0xFFBBBF24`/`0x03A80495`,
distance `0x080C9DAA`, laps `0x0018B36F`, kind icon `0xF97EC5D5`); the milestone and bounty packages have the header
`0xCFA23A2D` (shadow `0xB5117FDE` or `0x2D907846`) and the description `0x028049D6`; only the milestone package has the bounty
reward `0xB21D69BD`. The race package has no "locked" panel (that is the track select's `0x6B67D70B`). The icon grid lies at
y = +593, out of the screen until a message moves it. A real-install test (`rep_sheets/install_tests.rs`) keeps the object ids
honest.

## Data **[verified]**

- `Milestone::spawn` and `SpeedTrap::spawn`: the `SpawnPoint` key of every one of the 55 milestones and 39 traps names a
  collection with a `Position`.
- `GameplayData::bounty_jumps`: 12 collections `bounty_jump/<place>`; the field `0xDB89AB5C` gives 1 to 12, in the order of the
  labels `BLACKLIST_BOUNTY_SPAWN_POINT_01` to `_12`; every one has a position.

## Findings about the rewrite

- The rival challenge button started its boss race with `RaceOptions::default()` (`career: false`), so the result did not
  reach the Blacklist. It and the sheets now start a career race (`start_career_race`).
- `Career::from_profile_bytes` rebuilt no bin state and no race count: a reloaded career had every bin unentered. The races won
  are written to the race records (flag 2) and read back (`Blacklist::restore_progress`).

## Recorded category and bounty artwork **[verified]**

The existing 2026-10-27 PC reference recording (modded Black Edition, executable SHA-256
`bde12bdd158b7f861078ad4527f5a656f34c6068e4a2120f28044f92f0fa158c`) was reviewed without starting the game again.
At session time 210.4 s the overview shows crossed checkered flags for Race Events. At 213.4 s the bounty grid shows
the college/tree crest for the first four entries, coastal/sailing crest for the next four, and Rockport/city crest
for the ninth visible entry. The selected fifth entry's detail repeats the coastal crest. This is visual evidence
from the recorded modded reference; it does not independently establish every stock PC runtime path.

Matching texture records were read from the original-style Black Edition install with the existing JDLZ/TPK readers.
The decoded images match the recorded shapes. No extracted image is part of the implementation.

| Texture | Hash | Source package | Size / format |
|---|---|---|---|
| `RACE_EVENTS` | `0xEFC9662E` | `FRONTEND/FrontB.lzc` | 64×64 DXT3 |
| `BOUNTY_ICON_COLLEGE` | `0x8A21B882` | `GLOBAL/GlobalB.lzc` | 64×64 DXT3 |
| `BOUNTY_ICON_COASTAL` | `0x895EC0AE` | `GLOBAL/GlobalB.lzc` | 64×64 DXT3 |
| `BOUNTY_ICON_ROCKPORT` | `0x9129E7FB` | `GLOBAL/GlobalB.lzc` | 64×64 DXT3 |

Spawn numbers 9–12 share the Rockport region. The first visible Rockport entry and installed region-specific texture
support that regional mapping; the recording did not individually select all twelve locations. Installed regressions
check texture decoding and that grid/detail copies track the selected spawn across the scroll window.

## First confirmed milestone jump (2026-11-23)

**[exe]** PC retail 1.3, SHA-256 `80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`.
The milestones notification handler `0x551F80` checks career flag bit 9 on the dialog's Yes result
(`0x55233B`). The clear branch passes the pursuit tutorial movie to `FEAnyTutorialScreen::LaunchMovie`
(`0x525D50`) and sets bit 9. The set branch posts `0xC3960EB9`, which resumes the selected jump. Tutorial
notification `0x559920` posts that same message to the source package when dismissed with Accept or Start.
**[unconfirmed]** The contributor also reported a private Xbox 360 reference for one tutorial path shared by the
pursuit and photo-ticket rows. That source is not identified, so it is not counted as evidence here. The PC handler
above and the capture below are the record; neither was checked separately with a photo-ticket row.

**[live]** One modded PC play capture (executable SHA-256
`bde12bdd158b7f861078ad4527f5a656f34c6068e4a2120f28044f92f0fa158c`) shows the safe-house milestone sheet
receive Yes, then `FEAnyTutorial.fng` open. On dismissal, the sheet receives `0xC3960EB9` and the original
opens `Loading_Tips.fng` before returning to free roam. The paired remake capture went straight to loading.

## Dead ends

- The pending-jump consumer (`+0x11C` / `+0x111`): not looked for again.
- The in-game twins differ from the safe house packages in many object names (a diff of the name sets this pass), so they are
  not bound; the pause menu uses the safe house packages.

## Race sheet identities and results

PC 1.3, read-only inspection. Setup (00547E30) visits the bin's WorldRaces via 00601060,
005DA7A0 and 005FB710. AddRace (0051F120) excludes types 9 and 10. None of the installed
131 world races has either type. All have a positive route length, a localized name and an
event picture. Of these, 33 require the suffix that was lost when reducing a collection
name to three numbers. A reverse race can be filed under a different bin from its name.

RefreshHeader (00547730) calls 0056E560 on the complete identifier from 005FBA70.
The label resolver normalizes case. The map pack has separate reverse keys.
005FC030 reads the CopsInRace flag and selects between two language keys. Distance, cash and
laps come from 005FB850, 005FB920 and 005FBA00. The overview's bounty and cash labels recur here.

005DCA40 finds the event score. The panel reads time at +8 for types 0 through 4, then
the speeds at +14 and +12 scaled by 00527D40. Both speed fields are formatted even when zero. 00602320 updates top speed, average speed and
the mode-specific record. Types 1 and 3 use 005FFFD0, the best lap. The PC sheet comparison
uses one completed career. For the reversed sprint at slot ten of the last bin, the time and
average from its profile agree with both rotating phases in the recording.

The PC race sheet recording shows the bounty and cash panel at the upper right.
The installed package groups it under 0xfb80cdac. An off-screen check identified
the prompt replacement pass as the last code hiding that group.

The three installed safe house sheets answer 0xc519bfc4 with a push of
their named HELP package. Each answers both that message and 0x911ab364
with a scripted exit followed by pop. The sheet tip label is 0x61df9966.
The PC capture confirms Y Tips alongside B Back and A Accept. The in-game
milestones sheet has no such response.

The installed Bounty sheet keeps the PC Back group (0xc0a32823) outside
the controller strip. During a replay of the menu input with the installed
packages, its Back label (0x10b999) and the help panel's Back label both
appeared at y = 215 during the opening fade. The underlying group had faded
away by the time the panel finished opening.
