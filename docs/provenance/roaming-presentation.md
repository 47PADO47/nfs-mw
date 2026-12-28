# Roaming presentation sources

[Behaviour](../specs/roaming-presentation.md) and [zone prompts](../specs/world-markers.md)

The PC zone HUD constructor identifies Engage_Mechanic and EventIcon in
HUD_SingleRace. The two trigger entry paths select the centre texture through
the place and race-mode lookups, run the appearance scripts on that object
and the top segment, and request the engagement cue. The sibling phone
indicator has its own function. The group is shared with the infraction
notification. This resolves the earlier uncertainty in world-entry-zones.md.

The PC world-icon table pairs type 12 with no mesh and the installed pursuit
emitter group. The marker reset and phase rules come from the investigations
in pursuit-breakers.md and world-activity-icons.md. The PC photo constructor,
free-roam completion and the previously recorded replay camera selection in
race-finish-effects.md distinguish a speed capture from a race win.

Inspected the installed SMS_MailBoxes, SMS_Message, Pause_Main and tuning
packages. The message's leave sequence broadcasts the list and panel messages
500 ms apart. The pause return follows the existing frontend lifecycle evidence.
Audio fallback policy is a remake fix. No evidence that the original mutes
music on a retired camera. No game assets or executable code are included.
