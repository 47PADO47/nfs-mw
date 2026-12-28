# Career economy: flows, formulas and open questions

Continuation of [career-economy.md](career-economy.md) (state layouts and the infraction table). Same sources and
evidence tags. Code addresses are in [../provenance/career-economy.md](../provenance/career-economy.md).

## 2. A player pursuit ends: the order of events

Two pieces of code run when the cop manager removes a finished pursuit (`0x0043e8d0`). The second one is the career
recorder. **[exe]**

1. If the pursuit's slot at `+0x74` of the pursuit interface is clear (the pursuit was not busted, see 2.2), a listener
   method (`0x00411070`) runs for a player pursuit:
   - the "pursuits in a row" counter (object field `+0x50`) rises by one, and the script variables `pursuits_in_a_row`
     and `pursuit_evasion_time` (the pursuit duration) are written;
   - the gameplay manager is told "evaded" (`0x00602770`, argument 1);
   - the strike ticker for player 0 runs (flows 6.3);
   - a script event named `Event` is fired in free roam when a flag object exists;
   - the evade heat factor is applied to every car of the pursuing player (flows 4).

   For a busted pursuit the manager is told "not evaded" instead (argument 0) and none of the above runs.
2. The recorder (`0x00411240`) runs for every finished pursuit:
   1. Return at once when the current race event has the `ChallengeSeriesRace` flag (hash `0x1c650104`). Challenge series
      pursuits never touch the career record.
   2. Find the pursuing player (index 0 or 1) from the pursuit target. Anything else returns.
   3. Find that player's current car (`profile + 0xa8`), its `FECarRecord`, its career record.
   4. `bounty = rep_points_normal + rep_points_destroyed` of the perpetrator (interface slots `+0x44` and `+0x40`).
   5. Add the pursuit to the profile history (flows 5) with that bounty and the number of distinct infraction kinds.
   6. Add the pursuit to the record: the infraction mask (manager `0x0091e014`) goes into the **unserved** counters;
      then, if the pursuit was not busted, `evaded += 1` and `record.bounty += bounty`; otherwise `busted += 1` and
      nothing else.
   7. Tell the HUD side (a second perpetrator interface) the new **total** stable bounty.
   8. If not busted, post a message of kind `0x18` on the broadcast channel `0x20d60dbf` with (vehicle handle,
      **this car's** bounty). Note that `AwardPlayerBounty` posts the **stable total** in the same message
      (section 3.4), so the two senders disagree on the meaning of the value. **[unconfirmed]** which one listeners expect.

### 2.2 What "busted" is here **[unconfirmed]**

The recorder and the manager test slot `+0x74` of the pursuit interface (a byte at `+0xe8` of the interface object).
They treat a non-zero value as busted: the rap sheet labels `+0x14` "TIMES EVADED" and `+0x16` "TIMES BUSTED" and the
recorder raises `+0x14` exactly when the slot is zero. The only writer of that byte that was found stores a value derived
from the race context (zero only while a non-pursuit race event runs), which does not look like a bust flag. The slot
may be set from code that was not found. Until tested in game, model it as "the pursuit ended in a bust".

## 3. Bounty

### 3.1 Counters

| Counter | Where | Unit |
|---|---|---|
| Rep points of the running pursuit | two fields of the perpetrator (normal, destruction), read by slots `+0x44`, `+0x40` | points (rates in [ai-pursuit-heat.md](ai-pursuit-heat.md) 5.1) |
| Script variable `bounty_in_pursuit` | gameplay manager named float, set each update by `0x006013f0` | the sum of the two fields above |
| Car bounty | career record `+0x10` | points, banked at pursuit end |
| Stable total ("TOTAL BOUNTY", statistic 9) | sold history `+ sum of live records` | points |
| Best single-pursuit bounty | pursuit history, statistic 9 best pair | points |

There is no profile-level bounty counter other than the stable total. **[exe]**

### 3.2 Banking

Bounty reaches the career in exactly three ways: the recorder (section 2, evaded pursuits only), the script hook
`AwardPlayerBounty` (3.4), and the sold history (a sold car's bounty stays in the total). **[exe]**

### 3.3 Where scripts get their numbers **[verified]**

`gameplay.bin` scripts call `Game:AwardPlayerBounty(Bounty)` from the milestone progress handler and from the two speed
trap handlers. Typical values of the `Bounty` field: speed traps 4000 to 8000 (bins 15 to 10), milestone rewards from
500 to 220000 (values seen: 500, 5000, 8000, 11000, 16000, 19000, 24000, 30000, 34000, 35000, 46000, 60000, 70000,
76000, 80000, 90000, 94000, 100000, 114000, 136000, 140000, 180000, 220000), 100 for most race rows (200 collections).

### 3.4 `AwardPlayerBounty` and `GetPlayerBounty` **[exe]**

`GetPlayerBounty` returns the stable total for the player bound to the script (the same value as statistic 9).

`AwardPlayerBounty(amount)` as written:

```
rec = career record of the player's current car
rec.bounty = (rec.bounty + amount) / D          // unsigned integer division
post kind-0x18 message (player vehicle handle, stable total bounty)
```

`D` is read through a pointer stored at `0x008f5a50` that points at the dword `0x008f5a4c`, whose image value is **5**.
Findings:

- No instruction in the program writes `0x008f5a4c` or `0x008f5a50`; the only other reference takes the address inside
  the constructor of the gameplay manager (`0x005fa430`), a function dominated by integer-obfuscation arithmetic
  (mixed boolean masks and multipliers, and a trace hook). The data block around the value (`0x008f59f0` to `0x008f5a54`)
  looks like a node of a small set/add/subtract patch table. So `D` may be modified at run time by code that this
  analysis could not follow. **[unconfirmed]**
- Dividing the running total by 5 on every award would erase most of the bounty at each speed trap (awards of 4000 to
  8000) and make the milestone rewards meaningless. The pursuit-end path adds without any division.

The rewrite should therefore treat `D` as **1**: `rec.bounty += amount`. The factor of 5 is **[unconfirmed]** and
needs a run-time read of `0x008f5a4c` in the original to settle. Unit of the caller: points, the same unit as the
pursuit rep points. **[verified]** for the values in 3.3.

The hooks `StorePursuitRepForFE` and `SetRaceCompleteForFE` are empty (`ret`) in the PC build. `AwardCash` and
`AwardPoints` share one handler: it adds the amount to the **racer's score** in the race status (`0x005dc6d0`), not to
the profile cash. **[exe]**

## 4. Heat on the career record

Heat is the float at record `+0xC`. **[exe]**

- Written back when the player's car object is destroyed: `min(heat, 5.0)` (the 5.0 is the static float at `0x00890da4`;
  the value above it is replaced by 5.0). Applies in career mode only.
- Multiplied by a factor from the `pursuitlevels` collection `default` for **every** stable car (not only the current
  one) at three moments: pursuit evaded (layout offset `+0xa8`), career race won (`+0x84`), milestone completed
  (`+0x60`, no caller found). The `default` values given in [ai-pursuit-heat.md](ai-pursuit-heat.md) 3.3 are 0.95, 0.94,
  0.93; the pairing of offset to name follows the callers and is **[unconfirmed]** for the third.
- Set to 1.0 when the fine is paid in cash; set to 0 when a car is released from impound.

## 5. Profile statistics and pursuit history

The history object starts at `profile + 0x90e0`. **[exe]**

### 5.1 The ten statistics

| Idx | Name (the `frontend` collection of the same name) | Career total (`profile + 0x9c24 + 4 * idx`) | Source slot of the pursuit interface |
|---|---|---|---|
| 0 | `pursuit_length` | raw sum | `+0x18` (duration, rounded) |
| 1 | `cops_involved` | raw sum | `+0xa0` |
| 2 | `cops_damaged` | raw sum | `+0x94` |
| 3 | `cops_destroyed` | raw sum | `+0x98` |
| 4 | `tire_spikes_dodged` | raw sum | `+0xb8` |
| 5 | `roadblocks_dodged` | raw sum | `+0xa4` |
| 6 | `helis_involved` | raw sum | `+0x10` |
| 7 | `cost_to_state` | raw sum | `+0xe0` |
| 8 | `total_infractions` | computed: all unserved plus all served counters of the stable | pursuit's number of distinct kinds |
| 9 | `bounty` | computed: stable total bounty | the banked bounty |

Indices 8 and 9 are never stored in the raw array; the accessor (`0x005999f0`) computes them. Raw sums are updated only
for pursuits that were **not busted** (the history routine tests the same slot as the recorder). **[exe]**

### 5.2 History layout (relative to `profile + 0x90e0`)

| Offset | Meaning |
|---|---|
| `+0xa2c` | 5 entries of 0x38 bytes: best pursuits by bounty, sorted descending (a new one is inserted before the first entry with smaller bounty, the rest shift down, the fifth falls out) |
| `+0xb44` | `u32[8]` sums for indices 0 to 7 |
| `+0xb64` | 10 pairs `{car key, best value}` for indices 0 to 9 (best single pursuit) |
| `+0xbb4`..`+0xbd0` | 8 further sums (`+0xbb4` slot `+0xa8`, `+0xbb8` `+0xb4`, `+0xbbc` `+0xbc`, `+0xbc0` `+0xc0`, `+0xbc4` `+0xc4`, `+0xbc8` `+0xc8`, `+0xbcc` `+0xac`, `+0xbd0` `+0xb0`); in that order: roadblocks deployed, traffic cars hit, spike strips, helicopter spike strips, patrol cars, support vehicles, property damage value, property damage count ([career-rapsheet-2.md](career-rapsheet-2.md) section 2) |
| `+0xbd4` | key of the car of the last pursuit |

Top-5 entry (0x38): `+0` case number text `MW-` plus 8 random characters alternating digit and capital letter (12 bytes
with the terminator), `+0xc` car key, `+0x10` bounty, `+0x14` duration, `+0x18` slot `+0xa0`, `+0x1c` `+0x94`, `+0x20`
`+0x98`, `+0x24` `+0xa4`, `+0x28` `+0xb8`, `+0x2c` cost to state, `+0x30` distinct infraction kinds, `+0x34` slot `+0x10`.

### 5.3 Rankings **[verified]** + **[exe]**

The rankings screen ranks each statistic against 15 thresholds (descending). The rank is the 1-based index of the first
threshold that is at most the value; below all of them the rank is 16. "Career" uses the raw sum, "best" uses the best
single pursuit; the `_in_pursuit` collections hold the thresholds for a single pursuit. Thresholds (rank 1 first):

| Statistic | Career thresholds |
|---|---|
| pursuit_length | 14400, 13200, 12000, 10800, 9600, 8400, 7200, 6000, 4800, 3600, 3000, 2400, 1800, 1200, 600 |
| cops_involved | 1200, 1000, 900, 800, 700, 600, 500, 400, 300, 200, 150, 100, 75, 50, 25 |
| cops_damaged | 500, 450, 400, 350, 300, 250, 200, 150, 100, 75, 50, 30, 20, 10, 5 |
| cops_destroyed | 250, 225, 200, 175, 150, 125, 100, 75, 50, 25, 20, 15, 10, 8, 5 |
| tire_spikes_dodged | 100, 90, 80, 75, 70, 65, 60, 55, 50, 40, 30, 20, 15, 10, 5 |
| roadblocks_dodged | 200, 175, 150, 125, 100, 90, 80, 70, 60, 50, 40, 30, 20, 10, 5 |
| helis_involved | 30, 26, 24, 22, 20, 18, 16, 14, 12, 10, 8, 6, 5, 4, 3 |
| cost_to_state | 3000000, 2500000, 2000000, 1500000, 1000000, 750000, 500000, 400000, 300000, 200000, 150000, 100000, 75000, 50000, 25000 |
| total_infractions | 500, 450, 400, 350, 300, 250, 200, 150, 100, 75, 50, 40, 30, 15, 5 |
| bounty | 10000000, 8000000, 6000000, 4000000, 3000000, 2000000, 1000000, 750000, 500000, 250000, 150000, 100000, 50000, 10000, 5000 |

Single-pursuit thresholds: `pursuit_length_in_pursuit` 1800, 1680, 1560, 1200, 900, 600, 540, 480, 420, 360, 300, 240, 180,
120, 60; `bounty_in_pursuit` 1500000, 1250000, 1000000, 750000, 500000, 300000, 200000, 150000, 100000, 75000, 50000,
25000, 10000, 5000, 1000 (the other `_in_pursuit` tables are in [career-rapsheet-2.md](career-rapsheet-2.md) 1.5). Statistic 0 is
stored in ticks of 1/4000 s and the table is in seconds: the rank code multiplies the threshold by 4000 and the detail
screen multiplies the stored value by the float `0.00025` for display (same file, 1.3).

## 6. Busted consequences and impound

### 6.1 The infractions screen **[exe]**

Opened after a bust (busted-sequence.md). On construction:

- Sets profile flag `0x1000`. If it was not set before, and the player holds no Get Out of Jail Free marker (type
  `0x11`), **four** markers of that type are added to the first free inventory slots (inventory table `0x0091d928`, 12
  bytes per entry `{type, aux, 1}`). The strings table promises three in another place; the code adds four. This happens
  as the ticket opens, so its marker payment is available at once. When the screen's entrance is over the first ticket
  gives the focus to Pay with Marker and shows a help dialog (`0x9c14b5f1`, answer OK); a later one focuses Pay with Cash.
- The ticket shows the pursuit's infractions and fine, the car's other unserved infractions and fine (all unserved less the
  pursuit's), the total, the cash (`0x1930b057`) and the number of markers (`0x5b875870`, `0xea8aecd9`). With no marker
  the payment's text, picture and count run their grey script `0x163c76` and the button takes no focus.
- `this_pursuit_fine` = fine of the pursuit's mask; `total_fine` = fine of the car's unserved counters.
- `fine = sum(unserved[i] * amount[i])` with the amounts of flows 1.4; result 0 when all counters are 0.
- Remembers `cash_at_open`.

Two choices:

| Choice | Effect |
|---|---|
| **Pay with cash** (confirm id `0xb8a7c6cd`) | `cash = (fine > cash) ? 0 : cash - fine`; `strikes += 1`; decay counter = 0; all unserved infractions move to served; heat = 1.0; then the outcome test below |
| **Use a marker** (confirm id `0xb8a7c6cc`) | one type-`0x11` marker is removed; this pursuit's infraction kinds are subtracted from the unserved set and `busted -= 1`; no strike, no cash change, heat unchanged; the other unserved infractions stay |

Outcome after paying: `limit_reached = strikes >= limit`. If `limit_reached`: state = 2, message
`MW_BUSTED_STRIKE_LIMIT`. Else if `fine > cash_at_open` (not enough cash): state = 3, message
`MW_BUSTED_INSUFFICIENT_FUNDS` ("your remaining cash has been confiscated"; the cash is already 0). Otherwise the
screen closes. The strike-limit case wins when both apply. Entering state 2 or 3 sets strikes = limit and the countdown
to 5. **[exe]**

The marker-only path never impounds. A car that is already impounded cannot be driven, so a bust happens only in free
cars. **[exe]**

### 6.2 State machine

| From | Event | To |
|---|---|---|
| 0 | cash payment reaches the strike limit | 2 |
| 0 | cash payment, fine larger than cash at open | 3 |
| 2, 3 | countdown ticks reach 0 | 4 |
| 4 | release by cash fee or Impound Release marker | 0, strikes = 0, countdown = 0 |
| 2, 3 | release by Impound Release marker (the handler tests no state; see [busted-aftermath.md](busted-aftermath.md) 5) | 0, strikes = 0, countdown = 0, heat 0 |
| 0 | pursuit evaded, decay counter reaches 3 | 0, strikes - 1 (floor 0) |

Release by cash costs `round(0.25 * Cost)` of the car (static float `0x008f4310`; `Cost` is the `frontend`
collection field at layout offset `0x4c`, for example `tt` 35000, `skylinezt` 150000). The fee is paid by
`SpendCash`; heat becomes 0. An Impound Release marker (type `0x15`) is consumed instead of cash. An Extra Impound
Strike marker (type `0x14`) raises the limit by 1 up to 5 for a car in state 0 whose limit is below 5. **[exe]**

### 6.3 Tickers **[exe]**

| Ticker | When | For each live career record |
|---|---|---|
| Evade tick (`0x00580a40`) | player 0 evades a pursuit | state 0: decay counter + 1; when it exceeds 2: strikes - 1, counter = 0; strikes below 0 become 0. State not 0: countdown - 1 if above 0; at 0 and state not 4: state = 4 |
| Win tick (`0x00580990`) | the player finishes first in a career race event (race mode 2) | state not 0: countdown - 1 if above 0; at 0 and state not 4: state = 4 and the script event `0x78` fires (the "released" SMS) |

The evade tick is hard-coded to player 0. So the five-tick countdown runs on evaded pursuits **and** race wins, and
strikes decay only on evaded pursuits. **[exe]**

### 6.4 Losing every car

When the car-select handler's check finds no car in state 0 (`0x005811a0` returns less than 1) and the player owns no
Impound Release marker, it sets profile flag `0x800` and shows the `GAME_OVER` text. Cash is not consulted by this
check; the strings table also has `SB_GAME_OVER` which mentions cash, so another check may exist. **[unconfirmed]**
No code deletes a car because of busts; impound is the only loss. A car in state not 0 cannot be sold
(`CS_NO_DELETE_IMPOUNDED_CAR`). **[exe]**

### 6.5 Markers **[exe + verified]**

Markers and part unlocks share one inventory: a 63-slot table at `0x0091d928`, 12 bytes per slot `{u32 type, u32 aux,
u32 flag}`. A slot is free when `type == 0` and active when `flag == 1`. The earlier reading of this table as a "popup
queue" was wrong; the popup queue is a separate 6-slot table (last paragraph of this section). **[exe]**

| Role | Function | Behaviour **[exe]** |
|---|---|---|
| Add | `FUN_00576c50` | first free slot gets `{type, aux, 1}`; no duplicate check |
| Count | `FUN_00576f10` | number of active slots with the given type and aux; type 0xE with aux 0 matches any aux |
| Remove | `FUN_00576c90` | first matching active slot: `type = 0`, `flag = 0`; aux is kept |

Marker kinds: `0x11` Get Out of Jail Free (`out_of_jail_free`), `0x14` Extra Impound Strike (`add_impound_box`), `0x15`
Impound Release (`release_car_from_impound`). Kind `0x12` pink slip is a car, applied at once, not stored here. Kind
`0x13` `cash_bonus` adds cash at once and is not stored. Kinds come from a 12-byte name table at `0x008f5480`
(`{category name ptr, item name ptr or NULL, kind}`), searched by `FUN_00577590`. **[exe]**

**Who adds.** Reward apply `FUN_005a62d0` puts a non-cash, non-car kind into the table with `FUN_00576c50(0x91d928, kind,
0)` when its flag argument is non-zero; with flag 0 it queues instead (below). Its caller at `0x0062aa90` (undefined in
Ghidra) passes flag 0 only when the race status object exists and `FUN_005fbe00` on its event returns true, else 1.
Part unlock type 2 (engine) is granted once by `FUN_005a3950`, `FUN_005acb70`, `FUN_005ab450`, `FUN_0057f530`, gated by
profile flag `0x20000`. The infractions first-visit grant (6.1) writes inline in `FUN_0058cef0`, not through the add
function. **[exe]**

**Who counts.** Impound screen `FUN_007a34f0` counts `0x15`. Car select `FUN_007ada50` counts `0x14` and `0x15` as enable
tests only. The infractions constructor counts `0x11` into `this+0x3c` to enable the marker button. No number is shown:
no "you have N" string for markers was found (strings search: marker, jail, impound). **[exe]** Whether any screen prints
a count is **[unconfirmed]**.

**Who consumes (pay with a marker).**
- Infractions, use marker: `FUN_00576c90(0x91d928, 0x11, 0)` at `0x005a16be` (handler `0x005a15b0`, undefined in Ghidra).
- Release by marker: car select message handler `0x007ad490` (undefined in Ghidra), `FUN_00576c90(0x91d928, 0x15, 0)` at
  `0x007ad5b6`.
- Extra Impound Strike: same handler, `FUN_00576c90(0x91d928, 0x14, 0)` at `0x007ad4c5`. **[exe]**

**Popup queue (separate).** Six 12-byte slots at `0x0091dc1c` (table + 0x2F4), count at `0x0091dc64` (+0x33C). Not saved.
Producer: `FUN_00576b80`, reached from reward apply with flag 0 (rewards earned during a race event). Consumer:
**UNRESOLVED**. No absolute reference to it exists; reads go through the table base, and the offset scan gave candidates
(`0x0056032e`, `0x00560367`, `0x005627ca`, `0x0075d4b0`, `0x00760d9d`, `0x00772e07`) that were not checked. Resets:
`FUN_00576bd0` zeroes the queue; `FUN_005ab9c0` zeroes the queue and the 63 slots; the function at `0x008866b0` zeroes
both. **[exe]**

**Save.** The 63-slot table is one 756-byte block at file offset `0x5739`. `FUN_0057f7b0` writes it; `FUN_005ac950` reads it
back into `0x0091d928` (0xBD dwords). Checked in the saves: `mwo` has 45 active slots, all part unlocks (types 1 to 7:
brakes 5, engine 5, nitrous 5, induction 5, chassis 5, tires 8, transmission 12) and **no marker slots**; `stock` and
`NAME` are empty. **[exe + verified]**

**Why `mwo` has no markers.** The 4-marker grant in 6.1 runs only when profile flag `0x1000` (profile `+0xAC`, settings
`+4`) is clear. That bit is set in all three saves (flags word `0x001DF7F3`), so the grant cannot run in these saves. The
saves do not show whether `mwo` ever held a marker. **[verified]**

Consumer of the 6-slot queue, and which rewards carry kinds `0x11`, `0x14`, `0x15`: **[unconfirmed]**.

## 7. Cash

Cash is the `u32` at `profile + 0xb4` (career settings `+0xc`). **[exe]**

| Flow | Rule |
|---|---|
| Spend | `cash = max(cash - amount, 0)` (`0x0056d7a0`); never negative |
| Career race win | when the finishing racer is placed first in a race with race mode 2: `cash += round(event.CashValue)`, **every** win (not only the first); first completion also grants the event's reward objects |
| NIS shell (`NISShell`, the prologue's `16.8.1`) | no cash **[exe]**: the race-win cash is paid only in the finish record of the racer placed first (`NotifyRaceFinished`, see the row above), which the scripts call from the racing state's finish line; a shell never enters its racing state, so nothing is paid. `CashValue` is read with inheritance, so the shell's value would be the `race` template's 1,000 **[verified]**. The prologue then leaves 30,000, the values of `16.2.2`, `16.2.3` and `16.1.1` (observed in the running original, 2026-11-18) |
| Event reward of kind cash | `cash += round(reward.amount)` |
| Sell a car | `cash += Cost >> 1` (half the `Cost`, integer shift); the record's bounty, evaded and busted counts and both infraction sets move into the sold history first |
| Buy a car | `SpendCash(Cost)` |
| Part purchase | per cart item: `delta = item_price - credit`; if negative the player is paid the difference, else `SpendCash(delta)` |
| Release fee | `round(0.25 * Cost)` |
| Fines | section 6.1 |
| Start bonus | a flag-driven `+10000` (`0x0056d7c0`) |

`CashValue` per career bin **[verified]** (race rows of `gameplay.bin`; the dominant value for ordinary events, then the
other values in the same bin): bin 01 25000 (also 200000 for the epic pursuit); 02 20000; 03 18000; 04 16000; 05 14000;
06 12000; 07 10000; 08 8000; 09 6000; 10 5000; 11 4000; 12 3000; 13 2500; 14 2000; 15 1500 (also 5000). Some rows are 0
(pursuit-only events). `opm` rows 1000 to 10000, `collectors` 1500, challenge rows 0.

No cash cap was found in the code read. **[unconfirmed]** The static dword `9900` at `0x008f430c` has no reader.

## 8. Rap sheet screens **[exe]**

| Screen | Content | Data |
|---|---|---|
| `RapSheetMain.fng` | menu of the sheets | profile flag `0x10` unlocks it |
| `RapSheetVD.fng` (vehicle database) | one row per owned car: `CAR`, `BOUNTY`, `FINES` (fine of unserved counters), `UNSERVED` (count), status, `EVADED`, `BUSTED` | status text: impounded when state is not 0; "confirmed to drive" when busted count is not 0; else "suspected to drive" |
| `RapSheetRS.fng` | totals: bounty, fines due, fines paid, unserved, served, times busted | stable sums |
| `RapSheetUS.fng` | infractions by kind (`INFRACTION_TYPE_%d`), unserved or served toggle | per-kind sums |
| `RapSheetCTS.fng` | nine cost lines (quantity, unit price, cost) | pursuit history sums, [career-rapsheet.md](career-rapsheet.md) section 7 |
| `RapSheetTEP.fng` | per-pursuit entries (top-5 table) and the "clean record" text | history `+0xa2c` |
| `RapSheetPD.fng` | one pursuit's detail | |
| `RapSheetRankings.fng`, `RapSheetRankingsDetail.fng` | section 5.3 | |

The UI glue functions are `0x0052ca00`, `0x0052cbc0`, `0x0052cf40`, `0x0052e750`, `0x00532b90`.

## 9. Rust implementation notes

- Model `CareerRecord { limit, strikes, state, countdown, decay, heat, bounty, evaded, busted, unserved: [u16; 8],
  served: [u16; 8] }` per owned car and a `SoldHistory` with the same sums. Totals are derived, never stored.
- The recorder and the two tickers are plain functions of (record, pursuit result); keep the evade-only bounty rule.
- Treat `AwardPlayerBounty` as `bounty += amount` (3.4).
- Cash is one `u32`; spending saturates at 0.

## 10. Open questions

1. Run-time value of the divisor `D` of `AwardPlayerBounty` (3.4) and what writes `0x008f5a4c`.
2. Whether slot `+0x74` of the pursuit interface is really "busted" (2.2).
3. (Answered in [career-rapsheet-2.md](career-rapsheet-2.md): ticks of 1/4000 s, and the eight extra sums, section 2.)
4. The sender of the vtable method `0x00411070`; the player index is fixed to 0 there (co-op/split screen?).
5. Which check produces `SB_GAME_OVER`; whether cash can ever block game over.
6. Message kind `0x18` listeners: per-car or total bounty.
7. The names of the `ChallengeSeriesRace` neighbours `0xa4e6fcfd` (bit 14), `0x637584fe`, `0x4393f69b` in the race parameters.
8. Where the first-time marker count 3 (strings) versus 4 (code) is reconciled.
9. Any cash cap (none found).
