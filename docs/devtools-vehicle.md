# The vehicle panel and the rider's gear

Part of the [developer tools](devtools.md), which describes the frame, the keys and the controller. This page is about **one list of what a
vehicle can change**, read from the vehicle's own data and used by the panel and the console, and about **the rider's gear**.

## The vehicle options (`garage::options`)

The tools used to list customization from fixed tables: the Parts tab looped over the five model categories with the labels
"Body kit", "Spoiler", "Hood", "Roof scoop" and "Rims", so a bike showed its exhaust as a *Spoiler*, its brake discs as a *Body kit*,
and a Hood, a Roof scoop and a Window tint that it does not have. `VehicleOptions` ([ADR 0014](decisions/0014-vehicle-components.md),
[RIDE 6 bike upgrades](modding/ride6-bike-upgrades.md)) replaces that with the **slots of the vehicle on show**:

| Source | Slots | Name, group, choices |
|---|---|---|
| The vehicle's **components** (`[[slot]]` of a mod car: a RIDE 6 bike) | each slot of its definition, in its order | the slot's id as the label (`brake_discs`: Brake discs), its `group` (`looks`, `performance`, any a mod writes), the components it accepts with their own names, prices (when the data has one) and rules |
| The garage's **model categories** | body kit, spoiler, hood, roof scoop, rims, paint, window tint, rim paint, vinyl / livery, for a category the car's catalogue has choices in | the garage's words, group `parts` or `appearance`; a category a component slot maps onto (`exhaust` is kept as a spoiler, `rims`, `brake_discs` as a body kit, `bar_pad` as a hood: `nfsmw-data` `components::select`) takes the slot's name, group, prices and rules |
| The garage's **performance levels** | a ladder for each category the car's upgrade catalogue has stages in | group `performance`; a bike's levels are named by its ladder components (`Engine kit`), a car's are Stage 1, 2, 3 |

A car of the 2005 game and a car of the 2012 mod have no components: their categories *are* their components, and an empty category
(a car with no hood choices) is not listed. A vehicle with components lists them first, then the categories nothing maps onto.
There is one reader (`garage/options/build.rs`) and one writer (`change.rs`), so the panel, the console and the garage cannot disagree.

### Where a choice is kept

| Store | What it holds | Saved |
|---|---|---|
| A model category | the hash of the choice in `customization::Selection::parts` (a component choice is the hash of the car and the component, `select::choice_hash`) | with the garage's own selection (`my-cars.toml`, the save) |
| A performance level | `PerformancePackage::levels` | with the save, as for every car |
| **A component slot no category holds** | `customization::Selection::slots`: slot id to component id, the empty id meaning "emptied on purpose" | **saved with the car** since the shop reads the same model: in `my-cars.toml` and the career's `garage.toml` extension (`garage/presets.rs`, the `slots` table); the original save holds hashes only |

The third store is what lets *any* slot of a vehicle's components be changed, not only the seven the garage knows: a mod that adds a
`mirrors` slot to a bike gets it in the panel and the console with no change to the game, and `select::picks` (which resolves the
components the car draws) reads it, so the part appears or goes at once. A slot's `param` effects reach the physics only for the
slots the garage keeps (the performance ladders) **in the tools' own edits**; a component fitted in the shop, in whichever slot, reaches the physics (`PhysicsData::car_with_customization`, [bike upgrades](modding/ride6-bike-upgrades.md#in-the-shop)).

A change is **checked** before it is applied: the vehicle's rules (a component that needs another slot's tier, an empty slot that
cannot be empty) and the catalogue's (rim paint needs aftermarket rims; fitting other rims takes the rim paint off) are run on the
result, and when they do not hold nothing changes and the reason is the message. A blocked choice is shown with its reason.

## The vehicle panel (F11)

**F11** or `vehicle panel` opens it. It is **the one place for everything about the vehicle you are in**; the F6 garage keeps only the
choice of which vehicle to drive ([garage-overlay.md](garage-overlay.md)). It works in the world (the car you drive is dressed again where
it stands, speed kept) and in the car viewer (`view-car`, the asset viewer: the car on the floor is loaded again). `devtools vehicle <page>`
or `--open-garage --garage-tab performance|tuning|appearance|parts` opens it on a page.

| Page | What it lists | Driven by |
|---|---|---|
| **Parts** | the parts slots in groups: a car's body kit, spoiler, hood, roof scoop, rims; a bike's exhaust, rims, brake discs, bar pad; any slot a mod adds; a switch where all slots of a group can be emptied; everything back to stock | the vehicle's components, else its categories |
| **Appearance** | the paint finishes, paint, window tint, rim paint, vinyl or livery, the body colour; from the garage: vinyl colours, rim colour, gauges, the licence plate, *Back to stock* | the vehicle's categories (`[customization]` for a mod car) |
| **Performance** | stock, maximum, maximum with Junkman, then every ladder the vehicle has with its Junkman package | the vehicle's upgrade catalogue; a bike's ladders by its components |
| **Tuning** | the three tuning profiles and their sliders, locked where the equipment is missing (from the garage) | the original tuning model |
| **Lights** | the headlamps: type, daytime lamps, tone, brightness, spread and reach, kept for each car (from the garage) | the lamps' own data |
| **Setups** | whole setups (car, paint, parts, performance, tuning, gauges) under a name, in `garage-presets.toml` (from the garage) | |
| **Rider gear** | the five parts of the rider | the gear catalogue |

A slot is one row: left and right take the next choice, Enter opens the list of all of them, and `↺` is stock. A choice the vehicle's rules
refuse is not made and the bottom line says why.

The pages **from the garage** are the garage's own controls, drawn on the garage's model of the driven car: the draft starts as what is
applied and a changed draft is applied at once (`garage/hosted.rs`). They need that model, so the car viewer (no physics, no garage) shows only
the pages built from the vehicle's data. While a normal shop transaction owns the model the panel does not touch it.

## Console

| Command | What it does |
|---|---|
| `vehicle` or `vehicle slots` | the slots with numbered choices, the installed one starred, prices and blocked reasons; `vehicle set` takes those numbers |
| `vehicle set <slot> <choice>` | fits a choice at once. The choice is a number (0 is stock), a component id or a part's hash as listed, `stock`, `none` (empties a slot that can be), or a part of its name when only one fits |
| `vehicle reset` | every slot to stock, and the paint to the vehicle's own |
| `vehicle groups` | the groups with their slots, how many are changed, whether they can be switched, and what the data lacks |
| `vehicle group <name> <on\|off\|stock>` | switches a group of optional slots, or puts the group back to stock |
| `vehicle color <RRGGBB\|stock>` | the body colour of a vehicle that can be repainted |
| `vehicle panel` | opens the panel |
| `gear [list]`, `gear set <part> <choice>`, `gear stock` | the rider's gear, below |
| `devtools vehicle [page]` | opens the panel, on a page (`--exec "devtools vehicle parts"` in a screenshot run); [devtools.md](devtools.md) has the rest of `devtools` |

`vehicle slots` for a RIDE 6 bike lists `exhaust`, `rims`, `brake_discs` (and `bar_pad` on the bikes that have one) under `looks` with the
components of that bike, and `perf_engine`, `perf_chassis`, `perf_brakes` under `performance`; for a car of the 2005 game it lists
`body`, `spoiler`, `hood`, `roof`, `rims`, `paint`, `tint`, `rimpaint`, `vinyl` (the words the `parts` command and `view-car --part` use,
`Category::key`) and `engine`, `transmission`, `induction`, `nitrous`, `chassis`, `tires`, `brakes`.

A choice can bring others with it: when a vehicle's offer of a component has a `bundle` ([data model](specs/vehicle-components/data-model.md#offer)),
`vehicle set perf_brakes 2`, the panel and the performance shortcuts also fit the bundled components (the brake discs of the bike's
kit 2) and going down takes them off or fits the lower level's; the reply of the command names only the slot that was set, and the
next `vehicle slots` shows the discs fitted ([the shop](specs/garage-shop-components.md#3-rules-and-the-refusal-verified)).

### Groups on and off; the Panigale's road equipment

A **group** is the set of slots a vehicle's data lists under one `group` name. A group is **switchable** when every one of its slots is a
component slot that can be emptied (`optional = true`, or no default): `off` empties them, `on` puts back the default component (or the
first one when there is no default), `stock` puts back the stock choice. This is data-driven: the tools name no group.

A bike's **road equipment** (side mirrors, the homologation plate holder; 159 of the 293 bikes have some) is the optional slot
`road_equipment`, group `road`, that the importer writes ([modding/ride6-road-equipment.md](modding/ride6-road-equipment.md)):
`vehicle group road off` takes the mirrors and the plate holder off and `on` puts them back, and the panel's switch does the same. A bike
imported without the shop's options, or with neither part, has no such slot: `vehicle groups` then says so.
What the importer writes (the lights are still not offered):

- The exporter writes the parts `mirrors` and `homologation` (`parts.json`); a lights preset is a field (`neutral`). The importer kept
  them in the body solid, as it keeps a stock exhaust in the body of a bike with no exhaust slot.
- The importer gives each of them a solid of its own, as it does the exhaust and the bar pad (`<ID>_KIT00_MIRRORS`,
  `<ID>_KIT00_HOMOLOGATION`), binds them as parts (`role = "body"`) and writes one optional slot and one component showing them:

  ```toml
  [[slot]]
  id = "road_equipment"
  group = "road"
  accepts = ["r6:road.on"]
  default = "r6:road.on"
  optional = true
  ```

  with `r6:road.on` a component whose `part` effect shows `mirrors` and `homologation`. Nothing else changes: `vehicle group road off` and
  the panel's switch then take the road equipment off and on. (The slot's id has no garage category, so it is kept in `Selection::slots`, which the shop saves with the car.)
- The lights are a preset of the RIDE 6 vehicle, not a mesh; they would need their own component with a `behaviour` effect the game maps
  to the lamp setup. Not done.

The same mechanism was checked with a real bike's own data by writing an optional slot over a bike's stock bar pad in a test profile
(below): the pad goes and comes back with the group.

## The rider's gear

The rider's helmet, suit, gloves, boots and body are sold on a bike shop's Visual pages (`garage/rider_gear`,
[ride6-rider-gear.md](specs/ride6-rider-gear.md)): a mod lists them in `RIDER/GEAR/gear.json`. The tools change the same thing the same way:
`gear list` prints each part's numbered entries (1 is the rider's own gear, as in `--part rider-helmet=N`) with the worn one starred,
`gear set helmet 3` (or an id, or a part of a name, or `stock`) wears it, `gear stock` takes it all off. A choice is **kept in the
profile's `rider-gear.toml`** (`rider-gear-guest.toml` for the guest) exactly like a choice bought in a bike's shop, and the rider in the
world reads it at once (the rider's gear generation moves). The panel's **Rider gear** page has a row for each part with something
to choose. Gear is the player's, not the bike's: it can be set with any vehicle on show and is worn on the
next bike. **These tools are one of the two places that change the gear** (the other is a bike's career shop, where it is bought: [spec](specs/ride6-rider-gear.md));
there are no gear rows in the Gameplay options. The tools charge nothing and do not mark an item as owned.
The `rider_gear` setting off keeps the choice and shows the rider's own gear (the commands say so). The catalogue is read when a
bike's rider loads or the garage opens; before that `gear list` says no gear is available.

## Where the code is

| What | Where |
|---|---|
| The options (view model, edits, groups, text) | `crates/nfsmw/src/garage/options/` |
| The session store, the pick of a slot | `nfsmw-data` `car/customization.rs` (`Selection::slots`), `car/mods/components/select.rs` |
| The scenes' side | `viewer/mod.rs` (`vehicle_options`, `change_vehicle`), `scenes/world/garage/options.rs`, `scenes/car/vehicle.rs` |
| The panel, the gear | `crates/nfsmw/src/devtools/vehicle/` |
| The commands | `devtools/console/dev_parse.rs`, `dev_cmd.rs` |

## Verifying it offscreen

A test profile with a few real bikes (`BLACKBOX_PROFILE_DIR=<profile>`, `docs/modding/drive-script.md`), then:

```sh
nfsmw view-world --drive DUCATI_PANIGALE-V4-S-2025 --camera-mode hood --no-traffic --muted --wait-for-load \
  --exec "vehicle set exhaust 2" --exec "devtools vehicle" --screenshot panel.png --screenshot-delay 6
nfsmw view-car DUCATI_PANIGALE-V4-S-2025 --yaw 90 --muted --exec "vehicle set rims 1" --exec "devtools vehicle" --screenshot viewer.png
```

The unit tests are `garage/options/tests.rs` (the view model on component and category fixtures), `devtools/panels_tests.rs` (opening,
closing, focus), `devtools/console/dev_tests.rs` and `dev_parse.rs` (the commands),
`devtools/vehicle/gear_tests.rs` (the gear) and `nfsmw-data` `components/tests.rs` (the session slots).

## Limits

- A component slot no category holds (`Selection::slots`) is saved with the car by the shop and My Cars (`presets`), and the physics of a car
  with components read its `param` effects whenever the selection reaches the world (a shop purchase, a My Cars car, and the panel's own
  edits, which go through the same `apply_garage_selection`); the car viewer only dresses the model.
- The panel does not buy: it is a developer tool, like F6, and never touches the career's cash, markers or car records.
- The pages a vehicle's data builds work in the car viewer; the hosted ones (tuning, setups, vinyl colours, rim colour, gauges, plate) need
  the world's garage model. The console's `vehicle` commands cover the slots, the groups, the colour, the finishes and the performance
  (`vehicle set engine 2`); the tuning, the setups and the hosted appearance extras have no console command (`plate` and `parts` remain).
- The car viewer has no physics, so it lists no performance levels.
