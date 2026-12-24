# NFS: Carbon's city beside Rockport

An option of this project: the player points the game at an install of NFS: Carbon (2006), and that game's city, Palmont, joins
Rockport as one world that can be driven through without a load. Neither original game has this. Nothing of Carbon is shipped;
its files are read from the player's install and changed in memory.

## Turning it on **[built]**

The F5 panel, Places, "NFS Carbon's city": the folder of the install and a switch. They are kept in the config file:

```toml
[carbon]
enabled = true
folder = "D:/Games/Need for Speed Carbon"
```

The environment variable `NFSC_GAME_DIR` turns it on for one run and wins over the file. It is read when a world loads. Only
`TRACKS/L5RA.BUN` and `TRACKS/STREAML5RA.BUN` are needed, so any release of the PC game will do. When the folder is wrong or a
file cannot be read, the reason is logged and the game plays in Rockport as always. Off is the default.

## Joining the tables

Carbon's track has the same chunks as this game's. Its layouts differ where [the formats](#format-differences) say so.

- **Place.** Palmont moves by (-9500, 0, 0), which puts it west of Rockport with water between them.
- **Numbers.** Its section numbers rise by 10,000 (`JOINED`), so a section keeps its letter and no number is taken twice. Its
  scenery override indices have bit 15 set.
- **Tables.** Sections, zones, loading sections, prop shapes, prop hierarchies and roads are appended to Rockport's. No index,
  number or place of Rockport's changes, so races, triggers, speed traps and the career are as they were. Where both games
  have a prop by the same name, Rockport's shape and parts stay.
- **What is kept.** The zones whose centre lies in the free-roam city. The other canyons, the test tracks and the
  prologue's district are left out, with every section only they list.
  Every road that is kept runs through kept zones only: on a road without one the game stays in the last zone, and the land
  ahead is missing until the next zone begins.
- **The ocean** (`I99`) is added to what every zone of Palmont shows. Few of Carbon's zones list it, and the bottom of this
  game's sky would show there.
- **Collision.** Carbon keeps the packs of all tiles in one section (`Z0`). A pack belongs to the tile whose number is its own
  plus the LOD offset. The collision grid grows west and lists each pack's instances from their own bounds.
- **Ground a car feels.** The canyon's collision outside its own zones is off: its hills reach over Rockport's west highway.
  The asphalt and gravel of Carbon's drift tracks and one unnamed surface count as this game's asphalt and gravel; unknown
  ones made the car count as off the road, and reset it.
- **Weather.** Rockport's cloud and rain maps do not reach Palmont. Its places read them 8,000 m further east.

## Looks

Carbon is always night and has the light of its street lamps in the vertex colours. By day that light is wrong, so on roads,
ground and walls (effects 1 and 3) brightness above 72 keeps 35% of its excess, and every colour keeps half its tint, in the canyon 15%: its light is that of a sunset. Effects 4,
5, 25 and 26 have no counterpart by number here and are drawn as plain world surfaces. Water has its waves in the vertex
colours; it gets one dark colour instead. Its painted light is in [the props](carbon-props.md#lights-at-night-built). The
barriers that lock its districts (models `XO_TrackBarrier...`) are left out.

## The road between the cities **[built]**

It leaves Rockport's west highway by an exit neither game has, runs through a tunnel to one of Carbon's canyons, down that
canyon's own road to the shore, and over a bridge to Palmont. Rockport's closed road past the broken bridge stays as it is.

- **The canyon.** The lower half of one of Carbon's canyon tracks, 2.9 km of road, moves by (-1604, -9852.6, 33): into the
  empty land south of Rockport's mountains. A section moves with the part of the map whose zones list it, as much of the
  canyon's ground stands at the map's origin with its place in its vertices.
- **The canyon's zones** come before Rockport's in the table, because an empty zone of Rockport's covers that land and the
  first zone that holds a place has it. They are cut to x -2544..-620, y 900..2160, where Rockport has no road.
- **The exit.** 867 m from the southbound side of the highway: a slip road that starts with the slope and the camber of the
  highway 6 cm under it, a tunnel of 388 m that dips to 222 m under the low ground behind the first hill, and a viaduct of
  280 m over the gorge onto the bend of the canyon road. Two lanes.
- **The bridge.** 1,865 m from the straight before the canyon road turns away on the shore to Palmont's park road, which it
  meets heading along it, 80 m up. It starts 6 cm under the canyon road, comes up through it 38 m on and then lies on it as
  the canyon road bends off; it ends lying on the park road for 75 m. Two lanes that widen to four over the first 75 m, and
  back to the width of the street at the end. Its light rises over the first 180 m from that of the canyon road.
- **What is closed.** A concrete wall stands across the canyon road uphill of the exit. The end of it past the bridge lies
  behind the parapet.
- **Section.** The exit and the bridge are one section, made in memory: spans of 60 m with lanes, parapets, piers and the
  walls, ceiling and lamps of the tunnel in Carbon's own textures; a collision instance per span with a wall along each
  parapet; the sea below, with the opaque water of Carbon's far ocean; and the hillside under the park and the towers
  east of it, which Carbon leaves open, with a concrete foot under each tower that hangs in the air there.
- **Lamps.** Posts every 45 m on the parapets, on alternate sides where the road has two lanes, and lamps every 15 m under
  the ceiling of the tunnel. Their heads carry Carbon's lamp marker, so they light up at night as Palmont's do
  ([props](carbon-props.md)).
- **The backdrop.** The canyon's distant hills go all round it. What of them comes out west of x -1900, in the sea and in
  Palmont, is taken out, with the ridges that would be cut there bent down into the water instead, and so are the two
  ridges of Palmont's own (`PAN_Mnts_East`) that stand across the bridge. The last hill beside the canyon road ends in an
  open edge on its west side, which only the bridge shows: a rock face made here closes it, in a section of its own that
  is listed where the canyon is.
- **Zones.** One along the bridge, from 100 m past its start to 82 m before its end, shows what both ends show. The canyon's
  zones within 500 m of its start show the same, so Palmont is loaded before the deck is reached, and the zones of Palmont
  within 1,500 m of its end show the canyon: farther off its hills would show the sides Carbon left open. One along the
  tunnel, from 50 m before it to 60 m past its far mouth, loads both sides. Both come before all others: near-empty zones of
  the mountains and of Palmont's sea hold the same places. Zones within 1,500 m list the section.
  The canyon's own zones all count as part of the region: Carbon lists only those its race passes, and the game keeps the
  old zone where the new one is not listed.
- **Open backs.** One of Palmont's office blocks (`XBu_OfficeOldB`) has no wall on the side the bridge comes in behind. Its
  front stands there as well, mirrored.
- **Track path zone.** The tunnel is one of type 3, as Rockport's are.
- **Roads.** Nodes every 80 m link the highway, the canyon road and Palmont's streets for traffic and police.
- **What is in the way.** Props are hidden, walls across the way are taken out, and the ground is cut finely and pressed to
  1 m under a deck in the open, drawn and collision alike. A road that is there keeps its own surface. Where the tunnel
  enters a hill only what lies between its floor and its ceiling is opened. Where the bridge lies on a road, what would come
  up through the deck is pressed to 12 cm under it, the ground up to 2.5 m beside it to 2 cm under its edge, and from there
  the lawn in Palmont rises 0.6 m a metre. What passes over the deck with room for a car (4.5 m) stays there: the footbridge
  of the park, street lamps and trees whose foot is beside it. It is done as a section is read; the files of
  both games stay as they are.
- **The floor.** A dark plane 12 m under the sea lies below the bridge and all of Palmont. Its zones all list the bridge's
  section for it: without it the sky under the horizon shows through the water, bright orange at night.

## The rest of the city

- [Props, parked cars and the look at night](carbon-props.md)
- [The police](carbon-police.md)
- [The pursuit breakers](carbon-breakers.md)
- [The minimap, the world map and the GPS](carbon-map.md)

## Not done

- Carbon's emitters, scenery groups and drift or canyon areas are not read. Its event sequences are read for the
  [pursuit breakers](carbon-breakers.md) only.
- No races, police districts or shops in Palmont.
- The far city lights of Carbon's backdrop show by day as well.

## Format differences

Read from the files of one PC install; every record of the city parses with them (`install_tests.rs`).

| Record | This game | Carbon |
| --- | --- | --- |
| `SceneryInstance` | 64 B, fixed-point rotation | 96 B, `f32` rotation; info index at 0x54, an object id at 0x50 |
| Object spawner list | count at its own offset | count at 10; model 28, collision 32, attributes 36, override 40, id 44, flags 48 |
| Shading group | 104 B | 144 B: vertices 0x40, triangles 0x60, first index 0x64, indices 0x7C |
| Vertex data alignment | 128 B | 16 B |
| Vertices with tangents | 60 B, second UV | 52 B, no second UV |
| Effects 5, 25, 26 | - | the normal is stored after the UV |
| Vertex colour | B, G, R, A | R, G, B, A |
| Texture pack | version 5 | version 8: records of variable length with the name last |
