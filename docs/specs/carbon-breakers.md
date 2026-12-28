# Carbon's pursuit breakers

Part of [Carbon's city beside Rockport](carbon-world.md). Palmont's pursuit breakers run on this game's breaker system
([pursuit breakers](pursuit-breakers.md)): its event engines, cop zones, fragments, moment, map icons and section reset.
What Carbon adds is data: its smackable collections, its event engines and its track markers, read from the Carbon install
and given keys of their own. With the city off nothing is read; in Rockport no table changes, because every Carbon key is
moved out of the way of this game's keys.

## What is read **[built]**

| Data | Where | Format |
| --- | --- | --- |
| Smackable collections | `GLOBAL/ATTRIBUTES.BIN` | the modern attribute layout ([attributes](../formats/attributes.md#modern-layout-carbon-verified)) |
| Event engines | `GLOBAL/GLOBALB.LZC`, every event package | the 2006 layout ([event sequences](../formats/event-sequences.md#the-2006-layout-nfs-carbon-verified)) |
| Track markers (`IconMarker` and the moments' markers) | `TRACKS/L5RA.BUN` | as this game's `L2RA` markers |

Carbon's collections carry the field names of this game (`EventSequencer`, `DETACH_FORCE`, `no_trigger`, `start_sequencer`,
`MASS`, `ExplosionEffect`...), so a collection becomes this game's prop dynamics with the same reader.

## Which collections are taken **[built]**

A collection is a breaker's when its `EventSequencer` names an engine that breaks: one with an `EBreakerStopCops` zone or one
that triggers another (the same test as this game's [census](pursuit-breakers.md#which-models-carry-breakers-and-how-one-fires)).
Every collection an engine of those spawns as a fragment (`ESpawnFragment`) is taken with it, and so on down. Every other
Carbon smackable stays one of Carbon's [props](carbon-props.md) and reacts as before.

## Keys of their own **[built]**

Carbon names its collections and engines with the hash of this game; the same names (`gettystation`, `heavyconcrete_seq`...)
can name different data in both. Every taken collection and engine is given a new key: the 32-bit hash of the old key's four
bytes (little-endian) with `0xC0DE2006` as the hash's start value. The fragment events inside Carbon's packages are rewritten
to the new collection keys, and each taken placement's attributes to its collection's new key. An engine whose new key meets
one of this game's is left out with a warning; the install test checks that none does, for collections as well.

Carbon's explosions keep their flags in bytes; they are widened to this game's words when the packages are read
([the 2006 layout](../formats/event-sequences.md#the-2006-layout-nfs-carbon-verified)). The install test decodes every
event of the taken engines.

## Sound **[approximation]**

A taken collection's sound profile must be one of this game's smackables. It is the first collection along its Carbon parent
chain that this game has by the same name (`props` stand-ins), or that a fixed table maps: heavy metal objects to
`largemetalobject`, immobile metal to `hugemetalobject`, heavy and immobile wooden objects to `largewoodenobject`, light glass
to `glass`, and so on (`breakers/smackables.rs`). Anything else sounds as `largemetalobject`. The engines' own sound and
effect names that this game does not have (`EMomentStrm` streams of Palmont's structures, Carbon's effect names) play
nothing.

## The census **[verified]**

From one PC install (the ignored `every_breaker_of_palmont_has_its_engine_parts_and_collision` test):

- 138 engines in 134 packages, 254 smackable collections.
- 775 placements of taken collections; 77 of them open a cop zone. Within 30 m of one another they form 39 structures.
- `L5RA` has 37 `IconMarker` records, 36 of them in the joined city. 35 stand within 10 m of a structure.
- The one icon with no structure is at the Getty statue in the north-west. The statue's collection (`largemetalsupport`)
  names no engine in Carbon's data, so nothing there opens a zone. It stays one of Carbon's props.
- Four structures have no icon: three lone ice boxes or barbecues (`heavyconcrete_seq`) and one wooden scaffold.
  Carbon's track gives them none; they open their zones all the same.

## What differs

- **Models without parts.** The semi trucks (`XOs_SemiTruck`, `XOs_SemiTruckStrut`), the barbecues and the ice boxes have no
  model hierarchy in `L5RA`. Their engines open the zone and run the moment, but no piece of them falls: the whole model
  stays. Six other models lack some of the pieces their engines name (the oil pipes, the tyre and ice-cream awnings, the
  motel sign, a scaffold, a wooden floor); the pieces they have fall.
- **Entry actions.** Two of Carbon's 377 states (the gas pump's flame fragment and the Thunderbird strut) name an action to
  run on entry. The action is read and checked but not run.
- **Moments.** The engines' `EPlayRaceNIS` names Carbon's scenes. A scene this game knows (`WMGasStation`, `WMWaterTower`,
  `WMBoat`, `WMDriveIn`...) plays this game's cut when one of Palmont's markers for it stands within 75 m, as in Rockport.
  Carbon's own scenes (`WMDino`, `WMMontezuma`, `WMMotel`, `WMChicken`, `WMIceCream`, `WMCorporate`, `WMCrane`,
  `WMLuckystrike`...) are refused and the breaker falls without the cut.
- **Scenery groups.** Only the walls of the races are read of Carbon's scenery groups. The intact model hides and its
  pieces fall as in Rockport, with each piece's own collision.
- **Pieces that pass through the world** **[approximation]**. Carbon sets `NO_WORLD_COLLISIONS` on 14 of the taken
  collections, this game on 4 of its own. Most are big pieces that are also `immobile` (the T-Rex's top, the Montezuma and
  motel signs' tops, the facade's slab). This game's pieces move once spawned, so such a piece would fall through the
  ground and vanish. A piece that does not sink (`DROPOUT` has no speed) keeps the world's collisions here and falls over;
  how Carbon keeps it standing is not measured. Debris that sinks (the water tower's beams) keeps Carbon's setting.
- **Effects and events this game lacks.** Carbon's effect names and moment streams play nothing, and one event of
  Carbon's own (`0x7DF7F613`, at the start of most collapses) is left to the host as an unknown event.
- **The world map.** As in Rockport, only the minimap shows the icons during a chase.

## Checks

- `blackbox-attrib`: `a_table_of_sixteen_byte_exports_is_modern` and the ignored Carbon test, which reads the gas station's
  collection with its inherited fields.
- `blackbox-sequence`: `the_2006_layout_skips_the_engine_word_and_reads_past_the_entry_action`.
- `nfsmw-data`, `world::carbon::breakers`: new keys and fragment rekeying (unit tests), and two ignored install tests
  (`NFSMW_GAME_DIR`, `NFSC_GAME_DIR`): the census above, with each piece's art and collision, and the gas station's engine.
- In the game, a car driven at full throttle into the gas station (south-east, the pumps), the T-Rex, the water tower and
  the building facade fires each: the zone opens, the moment's scene is named, the structure falls and stays fallen.
