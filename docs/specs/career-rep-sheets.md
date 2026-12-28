# The reputation sheets: race events, milestones, bounty

What the rewrite does with the three pages behind the safe house item "Blacklist N" (the overview's options
`REP_SHEET_RACE_EVENTS`, `REP_SHEET_MILESTONE_EVENTS`, `REP_SHEET_BOUNTY`). The original's classes, handlers and the row
rules are in [career-rapsheet-2.md](career-rapsheet-2.md) section 5 and [career-reputation-overview.md](career-reputation-overview.md);
the addresses and what was read this pass are in [the provenance](../provenance/career-rep-sheets.md). Code:
`crates/nfsmw/src/frontend/career_screens/rep_sheets/`.

Evidence tags: **[exe]** read in `speed.exe` (Ghidra, read only), **[verified]** checked in the install's data or its
packages (`nfsmw dump-screen`, a real-install test), **[ours]** a choice of the rewrite where the original is not known.

## 1. The shared layout **[verified]**

The three packages (`SafeHouseRaceSheet.fng`, `SafeHouseMilestones.fng`, `SafeHouseBounty.fng`, all in
`FRONTEND/FrontB.lzc`) are one layout built from the same template as the custom race's track select: a title group
`0x242657CE`, the page counter ("3 / 9": the two static strings `0x5B805EE5` and `0x2E481779` and the "/" `0xF6586F97` are
hidden and the shadows `0x6F25A248` and `0xB2037BDC` carry the numbers), the map picture `0x0F365871`, two scroll arrows
`0x444969FD` and `0x444969FE`, and a group `0xCA9FA6F5` of nine icon buttons (`EVENT_ICON_1` through `EVENT_ICON_9`).
The installed packages arrange those buttons in three columns and three rows. The earlier twelve-slot inventory was
incorrect; it confused this layout with the challenge series' four-column grid. The package answers PAD_UP,
PAD_DOWN, PAD_LEFT and PAD_RIGHT with a game message and Accept and Back with pad bits only.

The remake fills the authored slots and plays their native highlight/unhighlight scripts. Left/Right wrap within the
current row; Up/Down move by three entries and stop at the first/last row. A row outside the three-row window scrolls
into view. The scrollbar uses the window's share of the total row count. The native layout is verified; these navigation
rules reuse the remake's array-scroller convention and still require a matched original-game comparison. **[ours]**

Each slot reads artwork and locked/completed state from the same entry that supplies the detail panel. Empty slots,
their vignettes and their markers are hidden. A click selects that visible entry and asks to launch only when allowed.
The wheel and scroll arrows move one grid row. The counter, details, active icon and remembered selection share one
index; memory is separate for each sheet/rival. Back returns to the overview at that rival. The Remastered vertical
list keeps its one-entry navigation. Installed-package playtest regressions are in `rep_sheets/playtest.rs`.

### 1.1 The map of the milestones and bounty sheets **[exe]** + **[verified]**

The two packages also have a pin `0xAF51DD73`: a group at the map picture's centre holding `Minimap_Icon_Car`. When an
entry is selected the original shows the whole-city picture `TRACK_MAP` of `TrackMaps.bin` (neither a race's picture nor
a `TRACK_MAP_UNLOCK_n` variant, whatever the career's stage). Its view is set to the whole picture, then eased to a
square 0.27 of the picture's side centred on the entry's marker (a milestone's or speed trap's `SpawnPoint`, a bounty
place's own marker). The marker's `Position` is placed with the open city's calibration (track 2000) as the HUD maps
place the car. The pin stays at the picture's centre and is turned to the bearing of the marker's facing, with
`Rotation` 0 when the marker has none. The view is not moved back inside the picture near an edge.

The rewrite eases from the current view instead of from the whole picture, and hides the pin with the picture when the
picture or the calibration is missing **[ours]**. Before this was added the two sheets hid the picture and left the pin
alone on the dark pane.

## 2. Race events **[exe]** + **[ours]**

Rows are only the free races (`WorldRaces`) of the viewed bin. Boss races
(`BossRaces`) belong to Challenge Rival and must not be appended to this page.
The CC0 reference's `UISafehouseRaceSheet::Setup` explicitly enumerates world
race hashes. The original builds rows in one of two modes: the viewed bin only (a flag on the
page, set when it is opened from the overview) or every bin from the career's stage up (see the provenance). The rewrite
has the first mode.

| State | Rule |
|---|---|
| Locked | the bin is not entered |
| Open | a free race of an entered bin |
| Done | the race is in the bin's `races_won` list, saved as flag 2 of its race record |

A done race can be run again. Use the complete installed EventID, including a reverse suffix, for
the request and saved score. For the translated name and the city picture replace dots with underscores
and uppercase the resource key. Do not remove the suffix or substitute another race on the same road.
A row gets its length from RaceLength and its picture from TRACK_MAP_<event>. The track list supplies the
preview crop when available. Start with the entire map if the track catalog is still loading.

The panel shows the race kind and its icon, name, cash, cop probability and the alternating stat lines.
CopsInRace selects Maximum when true and Minimum otherwise. The package cycles between distance and
laps even for a single lap. Its companion ticker shows the current career's bounty and cash.
**[exe]** **[verified]**

For the active career, use the per-event score in its profile. The time is the fastest lap for
circuit and knockout, the fastest completion for sprint, tollbooth and drag. A speedtrap score is
not a time. Show the installed empty time label for an absent result. The following two unsigned
fields store top and average speed respectively in hundredths of a metre per second. Convert to the
chosen unit and show two decimals, including 0.00 with the unit before the first run. Update completed career
runs before saving and preserve unrelated flags and scores. The quick-race records file remains
available to quick race. **[exe]**

The sheet opens on the first open race that is not done. Accept asks `REP_SHEET_RACE_CONFIRM` and, on Yes, leaves for the
world, which starts the event as a career race (`Command::LaunchEvent`, the same path as the rival challenge button). Its
result counts in the Blacklist.

## 3. Milestones **[exe]** + **[ours]**

Rows are the pursuit milestones of the bin (every state), then its speed traps. A milestone is locked (state 1), open
(2 and 3) or done (4); a trap is locked until the bin opens it and done once crossed fast enough. The title is
`BLACKLIST_PURSUIT_MILESTONES_<NN>_SHORT` and the text `BLACKLIST_PURSUIT_MILESTONES_<NN>` with `%s` replaced by the goal
(minutes and seconds for pursuit length and evasion time, a count otherwise), `NN` being the statistic type's label field.
A trap shows its threshold in the player's speed unit. The bounty reward is the row's bounty.
Pursuit icons reuse the installed statistic artwork used by challenge series/rewards; traps use the speedtrap mode icon.
The detail icon shares the selected slot's texture. Exact original icon variants remain unverified.

Accept on a done row does nothing (the original plays sound 7). On an open row it asks `REP_SHEET_MILESTONE_CONFIRM`
(`REP_SHEET_PHOTOTICKET_CONFIRM` for a trap). The first Yes on either row plays `pursuit_tutorial` in
`FEAnyTutorial.fng` from the safe house and sets career flag `0x200`. The tutorial returns control to the pending
jump when finished or dismissed. Later Yes confirmations jump directly. The selected row's spawn point and chase
rule carry through the tutorial unchanged. All 55 milestones and 39 traps have a spawn point **[verified]**.

**[ours]** The rewrite uses its full-screen movie player for the safe-house tutorial. The separate stock tutorial
package layout and the in-game version of this tutorial route remain open.

## 4. Bounty **[exe]** + **[verified]**

The 12 places are the collections `bounty_jump/<place>`; their number (field `0xDB89AB5C`, 1 to 12) is the `NN` of
`BLACKLIST_BOUNTY_SPAWN_POINT_<NN>` (the name) and `_DESC` (the hint). The first four places are always on offer, places 5
to 8 while the career's bin is below 13, places 9 to 12 below 9. Accept asks `REP_SHEET_BOUNTY_CONFIRM` and, on Yes, jumps
like a milestone. The one-time warning `blacklist_bounty_spawn_point_first_time` is not shown.

The saved PC reference shows regional crests in both the grid and detail panel: spawn numbers 1–4 use
`BOUNTY_ICON_COLLEGE`, 5–8 use `BOUNTY_ICON_COASTAL`, and 9–12 use `BOUNTY_ICON_ROCKPORT`. **[verified]** The installed
stock textures are 64×64; higher-resolution installed replacements keep their own resolution. The selected spawn
number supplies both copies, including after scrolling; list position alone
does not choose a crest. See the provenance's recorded-artwork section. The former repeated `MAIN_ICON_BOUNTY` badge
was a remake placeholder, not the reference's location artwork.

## 5. The jump **[ours]**

The original writes a pending jump (spawn key, flag `+0x111`) and leaves the front end as "Resume Free Roam" does; the
reader of the spawn key was not found. The rewrite leaves the safe house for a new world and puts the car on the road
nearest the point, as a respawn does (`WorldScene::start_at_point`). A co-op guest is put behind the lead.

## 6. Progress that is saved **[ours]** + **[exe]**

The races of a bin the player has won are kept as flag 2 ("won in career") of their race records, the list the original
saves after the stable; the bin counters keep the passed challenges. The wins of the side bins (18, 19, 21) are written the same way and the ladders read them back when the world takes the career.
A loaded career rebuilds each entered bin from them
(`Blacklist::restore_progress`): the races won, the boss races won, the challenges passed (milestones banked and traps
done) and the resting state. A bin above the career's bin is done; the others follow their gate. Before this was added a
reload forgot every race won and every rival state.

## 7. From the pause menu and in the Remastered look **[ours]**

The original opens in-game twins for the reputation overview, race sheet, milestones, and bounty [exe]. The remake opens
all four from Pause. The twins of the three sheets show the same rows. Their layout differs: a text there is a group with
the text and its shadow, the race sheet has no race icon and no track name, and all three show the career's bounty and
cash above the footer. Their titles are `BL_REP_RACE_EVENTS`, `PRP_HEADER_MILESTONES` and `TIP_BOUNTY_HEADER` [exe].
Rival Bio has no twin. Back goes to the pause menu. A Yes on a race starts it in the running world (`Scene::start_career_event`) and a Yes on a jump moves the car
(`Scene::jump_player`), then the game goes on.

The Remastered look has no overview package. Its Blacklist wall (the list of rivals) opens a list for the pressed rival:
Race Events, Milestone Events, Bounty, Bio and the Challenge Rival button (greyed while the rival's button is off, absent
for a beaten rival). Back from a sheet returns to that list, and from the list to the wall.

## 8. Sheet prompts and ticker

Keep the bounty and cash ticker above the map on the race sheet. Its panel
shares an object name with the profile header on other screens. Input-device
prompt replacement must preserve this panel.

### Sheet tips

Race Events, Milestones and Bounty in the safe house advertise Tips after
Back and Accept. The installed screens already push their own help panel
on the fifth button message. Use the actual menu button 1 binding, which
sends that message (1 on the keyboard or Y on an Xbox controller by default).
Keep the keyboard's navigation hint. Only the help panel offers Back while
it covers a sheet, including the first frame of the transition. Hide the
covered sheet's keyboard Back group as well as its controller prompts, even
when a script makes that group visible during the fade. The same Tips input
also dismisses the panel. Keep the selection and restore the sheet's route
and prompts when the panel closes.

## 9. Open

1. What switches the sheet to the second row mode (every bin from the career's bin up).
2. The flag for the one-time bounty warning.
3. Exact scroll animation and trap artwork.
