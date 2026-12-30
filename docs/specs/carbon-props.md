# Carbon's city: props, parked cars and lights

Part of [Carbon's city beside Rockport](carbon-world.md). Everything here applies only to Palmont's models and placements;
Rockport and a game without the city are unchanged.

## What a prop does when hit **[built]**

A placement's object spawner names its `smackable` collection by key (the AttribSys hash of the name). Carbon's
`ATTRIBUTES.BIN` has a later AttribSys layout than this game's reader knows, so Carbon's own values are not read. Most of
Carbon's collections share a name, and so a key, with one of this game's (`cone`, `bench`, `news_box`, `parked_car` and so
on: 6,533 of the 8,239 placements of the city proper; the canyon road joined since adds 240). The 33 collections only Carbon has get the collection Rockport gives the same
kind of prop:

| Carbon's | This game's | Placements |
| --- | --- | --- |
| `signpost`, `ironpole` (road signs, chevrons, median poles) | `mediummetalpost` | 1,300 |
| `streetlight`, `gettystationstrut` | `largemetalpost` | 28 |
| `trashbin` | `dumpster` | 143 |
| `scaffoldpipe`, `thickscaffold`, `thickscaffold_petro` | `scaffolding` | 70 |
| `buildingstrut`, `corporatestrut`, `gettymonumentstrut`, `parkedsemitruck_strut` | `largemetalsupport` | 12 |
| `icecreamroofsupport`, `icecreamroof` | `gazeboroofsupport`, `busstoproof` | 10 |
| shop signs, maps, `donut`, `motel`, `montezuma` | `largesign` | 14 |
| `trex`, `corporateglobe`, `craneload`, `parkedsemitruck` | `hugemetalobject` | 6 |
| `oil_stand`, `petro_oilpipe`, `petro_oilpipe_start`, `petro_transformer` | `lightmetalobject`, `largemetalobject` | 17 |
| `buildingfacade` | `heavyconcreteobject` | 2 |
| `togue_rail` (the canyon's guard rails) | `largemetalobject` | 133 |

Every placement then has this game's attributes; all but 20 of 8,479 have collision bounds (Carbon's own, joined with the
track). The names were found by hashing the strings of Carbon's attribute files.

## Pieces **[built]**

A prop that breaks has a list of parts: the whole model first, then its pieces. Rockport's lists mark each piece as internal,
so it is drawn only once it has come off. 35 of Carbon's (bus shelters, sign posts, maps, awnings) leave them unmarked, and
the pieces would flicker over the whole model. Every part of a Carbon prop with a whole model is therefore made internal.

## Parked cars **[built]**

Palmont parks the same three kinds of car as Rockport: `XOs_CarbodyA`, `XOs_CarbodyB` and `XOs_Minivan` (270 placements,
`parked_car` attributes). Their models, and the parts list and the keys of every level of detail in their placements, take Rockport's names
(`XO_CarbodyA_1b_00`, ...), so they are seated on the ground, take the player's replacement parked cars and behave as
Rockport's.

## Lights at night **[built]**

Carbon is always night; its lamp light is baked in the vertex colours, which are taken back for the day
([Looks](carbon-world.md#looks)). At night the city's lamps become this game's local lights instead:

- Carbon marks the head of each street and park lamp with a position marker of type 6 (this game's types end at 5). Each
  such marker within 10 m of its model's bounds is a lamp. One at 6 m or higher is a road light, a lower one a globe light.
  The glass beside it (within 1.5 m), when the model draws it with an `OBJ_LIGHT_` texture, shapes the glow.
- A model without lamp markers but with `OBJ_LIGHT_` glass gets a light per piece of glass. With its top at 2.5 m or more
  it is a globe light, at the head when the pole is on the same texture. Glass between 0.5 and 2.5 m is a bollard, whose
  faint light hangs a metre above it so that it does not burn the ground; the rest is a wall or ceiling lamp.
- A pane that lies flat in a ceiling holds many lamps; each piece of it gets its own light.
- The lamps on walls (`XOu_WallLight...`, `XOu_LowWallLight...`) shine down and away from the wall their glass faces from. The
  lamps of a whole block can be merged in one mesh (`..._DEINST...`): every separate piece of glass in it is a lamp.
- The lamps in tunnels (`XOu_TunnelLight...`, `XOu_TunnelColumn...`) shine the way their glass faces, by day as well. The small
  spots and ground lights (`XOu_SpotA...`, `XOu_GroundLight...`) do so at night. None of these counts as knocked over when it
  is placed at an angle.
- A lamp that Carbon only gives a halo card (lanterns, historic street lights) gets its light in the middle of the halo. The
  halo of a lamp that has its own light adds none, and neither do loose halo cards and far backdrops.
- Road signs glow like other signs but only throw back light, so the street gets none from them.
- The amber lamps on bends and islands blink with the marker clock and light the road like Rockport's.
- The flood lights on the ground (`XOu_Flood...`, about 800) point up at 51 degrees. Carbon paints their beam on see-through
  cards; here the cards are left out and a real light of 16 m shines along the same line, blue for the blue ones and warm
  for the others.
- The surfaces Carbon draws as lit windows (effect 25) and signs (effect 4) glow at night with the strength of this game's
  lit signs, and not by day.
- The other light Carbon paints on cards that add to what is behind them (the halos of lamps, the light behind windows, the
  glow around signs; by the name of their texture) shows at night in full and is gone by day.
- The painted beams into the sky (search lights, and one of 1.2 km over a casino) light nothing and are left out.
- The light behind windows and the rolling neon lie in the plane of the wall. They are lifted 4 cm off it, or the two
  flicker. Neon is lit by day as well.

- A placement Rockport's rules hide (the barriers of races) gives no light.
- The models of the elevated railway (`SKYTRAIN...`) are kept: its lamps hang under the track.

The lights follow the street-light switches, budgets, shadows and damage rules of Rockport's.

## Not done

- Carbon's own attribute values (masses, sounds, break forces) are not read.
- The light baked into the vertex colours stays reduced at night as by day.
- Carbon's emitters (steam, fountains) are not read.
