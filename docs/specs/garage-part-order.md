# Garage part order and unlock progress

How the original shop orders the choices of each customization list, which of them it offers, and how the
Blacklist unlocks them. The shop itself (prices, cart, markers, the unlock table layout) is
[garage-shop.md](garage-shop.md).

## Sources and evidence

**[static executable, 2026-12-18]** The original PC 1.3 executable (SHA-256
`80774c2e5d619b4f120b48d4462896fd504c263399d203a238769cffde1d253c`), read for behaviour only: the shop's part list
builder, the part-database search it calls, the performance package list, the part and category status checks, the
unlock checks, the bin-entry award, the visit counter and the status-icon setter. The CC0 reference
[dbalatoni13/nfsmw](https://github.com/dbalatoni13/nfsmw) (`CustomizeManager.cpp`, `CarCustomize.cpp`,
`UnlockSystem.cpp`) was used for names. The award table was read from the install's `gameplay.bin`, the unlock texts
from its language tables. No live menu of the original was compared yet.

## List order

1. A part list is built by searching the part database for the slot's search types, in the order the car's slot
   table lists them (at most two). Every part of the first type comes first, then every part of the second.
2. Within one type the parts come in the database's own order, which is the order of the installed part records.
3. Nothing sorts the list afterwards: not by name, level, brand or price. The menus that split a list (spoiler groups,
   rim brands and sizes, vinyl groups) filter it and keep that order.
4. The stock part is a record like any other and keeps its database position; in the installed data it is the first
   record of the slots that have one, so a list that puts "Stock" first shows the same order.
5. Decal zones and numbers are searched the same way.

Consequences for the installed data: hoods are grouped by level as the records are (not "HOOD 1, HOOD 10, HOOD 11"),
window tints start with the light tints, and the carbon fibre spoilers follow their own records instead of being
mixed in by name. A mod car's choices keep the order of its manifest.

The section order of the menus (parts: body kits, spoilers, rims, hoods, roof scoops; performance: engine,
transmission, chassis, nitrous, tires, brakes, induction; visual: paint, vinyls, rim paint, window tint, decals,
numbers, gauges) is fixed by the menu screens, not by the part lists.

## Which parts a list offers

1. The ordinary shop and My Cars leave out parts of the unique level (7) until the career settings carry the
   career-complete flag. A profile that beat an earlier career does not list them in a new one's ordinary shop.
2. The backroom lists only the parts it unlocks (below).
3. A vinyl needs its texture; vinyls of the special brand also need the collector's edition.
4. Locked parts below the unique level are listed and shown locked.

## Unlock progress

The unlock table has eight bytes per entity: career unlocked level, career new level, career visit count, then the
same three for quick race (see [garage-shop.md](garage-shop.md), "Unlocks and backroom"). A new level of -1 means
nothing is new.

### Awards

1. Entering a Blacklist bin walks from the bin below the current one down to the bin entered. For each bin it first
   sets every entity's career and quick-race new level to -1, then applies each of the bin's awards.
2. An award sets the entity's career level, career new level, quick-race level and quick-race new level to the
   award's level (at least 0). It sets them; it does not keep a higher value. The visit counts are untouched.
3. Race rewards do not carry part awards in the installed data.
4. The installed awards raise each entity in order through the bins: bin 15 opens level 1 of eleven categories, bin 2
   the last engine and induction levels. Bins 16, 3 and 1 award nothing.

### Unlocked levels

1. Level 0 is always unlocked; so is every level once the career is beaten, the profile has beaten a career, or the
   debug override is on.
2. Otherwise a level is unlocked when it is at most the entity's unlocked level in the half of the table the shop
   reads (career for the career shop and backroom, quick race for My Cars).
3. The backroom also unlocks one level above the career level, and, once the career level has reached the entity's
   highest ordinary level, every level below 8, which includes the unique parts.
4. The highest ordinary levels are: tires, chassis, induction, nitrous and paint 3; brakes, transmission, engine, body
   kits, gauges and window tint 4; spoilers 5; rims, hoods, roof scoops and vinyls 6.
5. A performance package's level is its global level: the category's highest level (3 for tires, chassis, induction
   and nitrous, 4 for the others) minus the car's package count plus the package number.

### NEW marks and visits

1. A part is new when its entity's new level equals the part's level. For gauges use the part
   for the selected HUD index. For decals and digits use the part available on the current body.
2. Each time the shop's main menu opens, every entity's visit count in the shop's half goes up by one; when it passes
   3 it returns to 0 and the new level to -1. The counts are not reset by an award, so a mark lasts one to four visits.
3. The focused choice shows the lock marker when it is locked, otherwise the NEW marker when it is new. The NEW
   marker can show on an installed choice.

A return from a category opens the main menu again and counts as a visit. Closing a prompt over the menu
does not. My Cars counts visits separately from career and the backroom. Refresh the displayed marks
as soon as a visit expires them. See [garage markers](../provenance/garage-markers.md).

### Category marks

1. The section, rim brand, vinyl group and decal location lists show one marker for the focused entry: the lock when the
   entry is locked, otherwise NEW when it is new, otherwise nothing.
2. An entry is new when its entity's new level is anything but -1. The sections, Rims, Vinyls and Decals are new when any
   entry behind them is. Rim brands use entities 25 to 34 in the order of their list, vinyl groups 35 to 42, rim paint 24,
   numbers 43, gauges 17, window decals 44, door decals 46 and rear quarter decals 48.
3. Decal locations are locked below a level of their entity: 1 for the windows, 2 for the doors, 3 for the rear quarters.
   Decals is locked while all three are.
4. A rim brand and a vinyl group are locked while none of their listed parts is unlocked; Rims and Vinyls while all of
   theirs are. The other categories hold a level 0 part, so they are never locked.
5. The installed awards never name a rim brand, a vinyl group or rim paint, so only their first marks of a new career show.
6. For the individual paint choices, the PC game uses entity 23 for both body paint (slot 76) and
   rim paint (slot 78). Entity 24 belongs to the category mark above them. This applies in both the
   career shop and My Cars. See [marker announcements](../provenance/marker-announcements.md).

### Locked text

A locked choice shows the unlock text `CUSTOMIZATION_<category>_<level>` of its category and level, where the
category is one of `PARTS_BODYKITS`, `PARTS_SPOILERS`, `PARTS_HOODS`, `PARTS_ROOFSCOOPS`, `PARTS_RIMS`,
`PERF_ENGINE`, `PERF_TRANSMISSION`, `PERF_SUSPENSION`, `PERF_NITROUS`, `PERF_TIRES`, `PERF_BRAKES`, `PERF_TURBO` or
`PERF_SUPERCHARGER` (by the car's induction), `VISUAL_PAINT`, `VISUAL_RIMPAINT`, `VISUAL_WINDOWTINT`,
`VISUAL_NUMBERS`, `VISUAL_HUDS`, `VISUAL_VINYLS` and `VISUAL_DECALS`. Performance packages use the global level. When
the text is missing the original shows its default-string error text.

Reveal the notice group on a locked choice. On leaving it, let the package fade the last notice away.
The lock and NEW badges use their respective entrance scripts, including when returning from another
page. Keep the fitted or cart marker independent of these badges.

### A refused Accept

Accept on a locked choice, on one in the cart or on the installed one does not add anything: the mark that says why (the
lock's `0xCFFB7033`, or `0xD0582FEB` for the other two) plays its script `0x0280164F` again and the front end's "wrong"
sound plays (cue 7) **[exe]** (`0x007AA200`, `0x007AA230`, `0x007AA260`). On the installed choice the part that would
have replaced it leaves the cart first **[decomp]**.
The door number refuses for its two digits together and leaves the cart alone; the paint page has no such answer
**[decomp]**.

### The backroom

The button needs a marker, and an ordinary car. A turbo or supercharger marker without such a part on the car, or an N2O
marker without nitrous, first brings a notice (`0x003B3E83`, one button OK). After it the backroom opens only when the
player holds more markers than there are such unusable kinds **[decomp]**.

## Not yet matched by the remake

- Vinyl groups and rim brands are listed only when the car has parts in them; the original lists all and locks the
  empty ones.
- The visit count is taken when the shop opens, not each time its main menu is shown again; My Cars does not count
  visits.
- The collector's-edition check of special vinyls is not modelled.
- A missing unlock text falls back to the remake's own lock message.
