# The police in Carbon's city

Part of [Carbon's city beside Rockport](carbon-world.md). The police of this game work in Palmont as they do in Rockport: the
same code, the same tables of the install, and what Palmont's own track file adds. Nothing here changes Rockport's tables, so
with the city off, and in Rockport with it on, the police are as before.

## What needs nothing **[built]**

The police read the world through its road network, its collision and its track path zones. Palmont's roads join the network
([Joining the tables](carbon-world.md#joining-the-tables)), so with no code of their own:

- **Patrols** come from the traffic's cop share on Palmont's roads, once the start-of-session lockout ends, and start a chase on
  an offence as anywhere.
- **A chase** places its cops along the cop roads round the player, calls backup and support, forms up, and ends busted or
  evaded with the cool-down. The levels, waves, formations and support tables are the install's, which name no place.
- **The helicopter** follows at its heights above the player. Its floor over Palmont is made here: see
  [below](#the-helicopters-floor-built).
- **The arrest** returns the car to the last respawn marker the career has, which is in Rockport: Palmont has no safe
  houses.

## The road between the cities **[built]**

A chase places its cops only on segments open to cops (`NO_TRAFFIC` and `COPS_XOR_TRAFFIC` both set or both clear). Those of
the exit, the canyon road and the bridge have both clear, so traffic and cops use the whole way. Its tunnel is a zone of type
3 of its own.

## Roads closed to traffic **[built]**

Rockport marks the roads its traffic does not use (`NO_TRAFFIC`): 1,101 of those 1,115 have no traffic lane, and only 2 of
its 1,960 open roads have none. Its roadblocks and spike strips refuse them. Carbon does not mark its own. So a road of
Palmont without a traffic lane at either end is closed to traffic, but for the crossings between roads. The shortcuts
through alleys and buildings (bit 11 of the flags, 155 roads, all with a racing lane only) are closed to placing cops as
well; the others (docks, yards) stay open to cops alone. Bit 11 means a low helicopter here and is cleared.

## The helicopter's floor **[built]**

Rockport's stream file has a sheet of heights the helicopter keeps above (`HeliSheet`); Carbon's has none. Palmont's floor
is made from what stands there as its sections load: the highest point of the models in each square of 6 m, with those up to
12 m round it, and 8 m on top. It slopes between the squares as the sheet does, so the helicopter's rules work unchanged.
Lights, the sky, the far views and what only reflections show do not count; a model of the shared sets counts with its box.
Over the roads it lies 20 to 36 m up for half of them; Rockport's sheet 13 to 30 m. Where both cover a place the higher
counts. A section adds its heights once, the first time it is read.

## Track path zones **[built]**

Carbon's `TrackPathZones` records have this game's layout ([road-network](../formats/road-network.md#track-path-zones-0x3414a-decomp--verified)),
and the types both games have mean the same. The zones of the joined parts that are of these types are moved with their part
and added after Rockport's:

| Type | Name | Read by |
| --- | --- | --- |
| 3 | Tunnel | the helicopter, which cannot see into one; the shelters below |
| 4, 5, 7 | Overpass, small overpass, garage | the shelters of the cameras and the weather, which test their height; the speech's enclosures |
| 8 | Hidden | the hiding spots |
| 10 | Dynamic | the speech's enclosures |

Carbon gives zero as the height of its hiding spots; a zone without a height holds the player at any height, as in this game.
Its hiding spots name no scope (data word 0 is 0), so they hide from cars and the helicopter alike.

Left out: the streaming predictions (6), which name Carbon's own section numbers; the traffic patterns (9), which name patterns
this game does not have (Palmont's traffic takes the pattern it has); and Carbon's own types above 14. Carbon has no no-cop-spawn
(13) or pursuit-start (14) zones in the city.

## Street names **[built]**

A road's speech id names its street in the cops' radio. Carbon's ids are its own, and the same numbers here name streets of
Rockport, so Palmont's roads lose theirs: the cops there name no street and call no district, which the radio already does on
any unnamed road.

## Not done

- A chase forced with the console on the bridge does not always get a first cop: it was seen both with and without one.
  Chases that come from the city keep their cops there.
- The helicopter's floor knows only the sections read so far; those ahead of it have none until they load.
- No street or district names on the radio in Palmont.
- No safe houses in Palmont: an arrest there returns the car to Rockport.
- Some of Palmont's pursuit breakers open their zone without falling pieces or without the cut: see
  [its breakers](carbon-breakers.md#what-differs).
