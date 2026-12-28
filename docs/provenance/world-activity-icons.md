# World activity icon provenance

The installed retail PC 1.3 executable (SHA-256
`80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`) contains
a consecutive 17-entry table of icon type, model and emitter-group hashes.
The same type order and model/particle structure are declared in
[dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw), CC0-1.0,
`Gameplay/GIcon.h`. Installed InGameA supplies matching model names and the
installed attributes database supplies the matching emitter group names.
The executable was inspected for behavior; no executable code or assets are
copied.

2026-10-28: retail PC static inspection added placement, ground-snap and
pursuit-phase rules to the spec. The reference's PC symbols identify
`GZoneTrigger` construction, `RefreshZoneIcons`, `UpdateTriggerAvailability`,
`UpdatePursuit`, `UpdateIconVisibility`, `GIcon::SnapToGround` and
`GIcon::SetPosition`; its generated gameplay header identifies TargetActivity,
engagetrigger and BinIndex. Ghidra program identity matched the hash above.
Synthetic tests check phase transitions, authored positions and ground-snap
eligibility. No matched original runtime capture was performed for this pass.

A read-only installed-data census found 146 non-template engage triggers,
all with radius 25 m and nonzero elevation. Their 146 distinct TargetActivity
keys all resolve to races with a start grid. TargetActivity hashes to
0x277566F3, matching the constructor's field access. Positions round-trip
through map-to-physics and physics-to-render conversion without displacement.

2026-11-23: in the same PC executable, GManager::RefreshSpeedTrapIcons
(0x5e9de0) sets both visibility bits for an armed, incomplete camera and
clears them otherwise. GIcon creation (0x5ec270) reads 12-byte records at
0x8f5a5c. Type 13 has model hash 0xc1fd605b and emitter-group hash 0x60bb33ec.
Type 6 uses a different mesh and shares the emitter group. GIcon::Spawn
requests geometry and particles independently. The stock InGameA pack has
the type 6 geometry but does not contain the type 13 name or hash.
GatherVisibleIcons (0x5e4940) requires both visibility bits and sorts admitted
icons by distance in the horizontal plane. It does not test the pursuit
state. The installed tests resolve the shared particle group and exercise
the bin 15 career camera through the world activity list. A matched free-roam
frame comparison is still open.

PC icon record 14 has the same model and emitter hashes as 13. The minimap type table
(see world-map-ghidra.md) gives a separate object prefix. The eight objects were checked
in HUD_SingleRace and the orange rim placement, overhead symbol and retirement of the
passed camera against a player's PC recording of a speed-trap race. GatherVisibleIcons (0x5e4940) sorts by planar distance before UpdateGameplayIcons (0x57a300)
consumes at most eight objects of each type. The recorded speed-trap course has ten camera slots.
The generic checkpoint dot was absent on the recorded approach.

The installed speed group emits FX_MILESTONE_SPEEDTRAP at 0.5 Hz, lifetime 3 s,
and FX_MARKER_BG at 2 Hz. Both sit 4.5 m above the point. In a renderer-free
timing check the foreground still had zero opacity two seconds after admission.
The normal 250 m activity radius let a car at 100 m/s reach the camera before
the foreground was bright. Using the group's own 1000 m FarClip for both types of
cameras is a presentation choice. It does not change the sphere used for scoring.

PC UpdateGameplayIcons (0x57a300) admits both camera types under the same mask
(0x100000, type table 0x8f3ab8). Its placement path (0x57a1f0 to 0x5675d0)
puts them on the rim at 0.06 map widths and fades them between 0.125 and 0.23.
RefreshSpeedTrapIcons (0x5e9de0) supplies the visibility bits for free roam.
The Custom HUD applies this fade in units of its own elliptical radius.
