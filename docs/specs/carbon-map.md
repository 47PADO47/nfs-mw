# Maps of the joined world (NFS: Carbon's city beside Rockport)

The minimap, the world map and the GPS of a world with Palmont joined ([carbon-world.md](carbon-world.md)). Neither game
has a picture of the other city or of the road between the two, so this project paints one from the joined road
network when the world opens. With the city off, or without a Carbon install, nothing here runs and every map is the
game's alone. Code: `crates/nfsmw/src/hud/joined_map/`, `crates/nfsmw/src/frontend/world_map/joined.rs`.

## Why not Carbon's own pictures

Carbon's `TRACKS/L5RA/` has two minimap files of one district only (`MINI_MAP_CASINOTOWN_LOCKED.BIN` and
`_UNLOCKED.BIN`) and `TRACKMAPS.BIN`, the pictures of its races. Its free-roam minimap is not a set of tiles. The road
between the cities is this project's own and will change. So the pictures are painted from the road network, which holds
both cities and the road between them, wherever that road runs.

## The pictures **[built]**

Made once per road network on a worker thread after the HUD has the roads (`HudState::map_roads`), and added to the UI
textures under their own names. They stay while the HUD is hidden (free camera, a cutscene) and go when the world is
Rockport's alone again. Their look is read off the game's pictures: the ground is the median brightness of
Rockport's picture: the median of its grey road pixels, for main and side roads alike (its blue ones are water). A road that
ends within 45 m of another is drawn up to it. Paths are half
way between the side roads and the ground. Roads are 34 m (main), 24 m (side) and 12 m (path) wide, as broad as Rockport's look.

- **Extra minimap tiles** `MINI_MAP_JOINED_CHOP<n>`: a square over every road point that Rockport's minimap picture
  does not show, with 400 m round it, cut into tiles as wide in metres as Rockport's (832 m), so the minimap keeps its scale;
  11 x 11 for Palmont and the bridge. 256 pixels a tile, DXT1 with mip levels, additive like the game's. A tile with no
  road is a plain one of 128 pixels: smaller ones show a dark edge where they are drawn wide.
- **World map pictures** `TRACK_MAP_JOINED`, `TRACK_MAP_UNLOCK_1_JOINED`, `TRACK_MAP_UNLOCK_2_JOINED`: the least square
  holding Rockport's picture and the extra one, with the career stage's own picture in Rockport's place (resampled to
  the same pixels per metre, at most 4096 a side) and the other roads painted round it.

## Minimap **[built]**

Rockport's picture stays wherever it has the roads round the car. It also covers the hills with the exit and the canyon
road (x -1300..-590, y 900..2640, south of Rockport's coast road) but shows nothing there. In those hills and off it, where the extra picture covers the car, the minimap takes
the extra tiles and their calibration; the HUD's pieces, masks, blips and arrow work as on Rockport's, and icons stay on the same circle at its edge. A tile is drawn
128 HUD units wide as the game's are, so the whole extra picture is `side x 128` units wide for the blips. The Custom
HUD's map draws the same tiles (`MapPicture` with its own number of tiles a side).

## World map **[built]**

With the joined picture made and no race's own picture shown, the map's picture is the joined one and the blips, the
cars and the GPS route are placed by its square. It opens as wide as Rockport's picture, so Rockport looks as before,
centred on Rockport or, when the player is off Rockport's picture and on the extra one, on the other city. The four zoom
levels count from there and read x1.0 to x5.0 as before; one more level out shows the whole picture (x0.4 or so). Zoom
All (Z) goes back to the first view.

A click on the picture away from every blip asks "Activate GPS?" for that place, since the other city has no blips. It
does nothing in Rockport alone.

## GPS **[built]**

The route is found over the joined network, so a place in the other city or across the bridge is reached as any other.
Its end is a blip on both maps; the Custom HUD draws the route line, which the original HUD does not have.

## Not done

- Water, parks and buildings are not on the painted pictures: only roads.
- The extra picture's ground and Rockport's picture meet at a straight edge on the world map.
- Palmont has no blips of its own (no races, shops or safe houses there).
