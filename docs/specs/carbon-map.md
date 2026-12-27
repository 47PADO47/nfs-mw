# Maps of the joined world (NFS: Carbon's city beside Rockport)

The minimap, the world map and the GPS of a world with Palmont joined ([carbon-world.md](carbon-world.md)). When the world
opens, this project draws a picture of the whole of it: Rockport's own picture in its place, Palmont's roads from Carbon's
own drawing of them, read from the player's install, and the road between the cities from the joined road network. With the
city off, or without a Carbon install, nothing here runs and every map is the game's alone. Code:
`crates/nfsmw/src/hud/joined_map/`, `crates/nfsmw/src/frontend/world_map/joined.rs`,
`crates/nfsmw-data/src/world/carbon/road_picture.rs`.

## Carbon's own drawing **[verified]**

`TRACKS/L5RA/MINI_MAP_CASINOTOWN_UNLOCKED.BIN` is, against its name, the drawing of the whole of Carbon's world: a texture
pack of 256 tiles `MINI_MAP_CASINOTOWN_UNLOCKED_CHOP<n>`, 16 along a side, numbered along the rows from the top left, of 256
pixels and 1000 m each. The low corner of the whole is (-7300, -2000) in Carbon's own map. It shows the roads white on black
at the width they have, with a gap between two carriageways and a dark edge where one road passes over another, and nothing
else. Palmont is on columns 7 to 14 and rows 9 to 15; the rest are the canyons and test tracks. Its textures are packed in blocks
([bchunk.md](../formats/bchunk.md), section 2).

Checked: more than nine in ten places of the city's road network lie on a drawn road (the rest are paths through yards and
buildings). `_LOCKED.BIN` is the same drawing, dimmed.

## The pictures **[built]**

Made once per road network on a worker thread after the HUD has the roads (`HudState::map_roads`), and added to the UI
textures under their own names. They stay while the HUD is hidden (free camera, a cutscene) and go when the world is
Rockport's alone again.

- **Look.** Everything is read off the picture of Rockport that is installed, which may be a mod's: the greys of its land, the
  brightness of its roads, its deep sea and its coast. So a sharper or differently coloured map is matched, and the pictures are as many
  pixels a metre as it is (an extra tile 256 to 512 pixels a side, a world map picture at most 6144).
- **Roads.** Palmont's come from Carbon's drawing, shown larger through a smooth curve and with edges as sharp as the
  picture's own pixels allow. Those between the cities come from the network, 34 m (main), 24 m (side) and 12 m (path) wide. All
  are Rockport's light grey with its dark edge of 12 m, which tells a road that passes over another from a crossing. When
  the drawing cannot be read, the whole of Palmont is drawn from the network.
- **Land and sea.** Neither game's map has a coast for Palmont, and the land between the cities is this project's. The coast is traced
  from the ground of the city; the greys of the land follow the heights of the roads, as Rockport's do.
- **The join.** West of Rockport's picture its land goes on to the shore in the greys of its edge, whose borders wind more the
  further they are from it. Past its other edges the picture goes on as in a mirror and sinks into the sea over 280 m. A road that goes on past the edge has no dark line across it.

They are used as:

- **Extra minimap tiles** `MINI_MAP_JOINED_CHOP<n>`: a square over every road point that Rockport's minimap picture
  does not show, with 1200 m round it, cut into tiles as wide in metres as Rockport's (832 m), so the minimap keeps its scale.
  Rockport's picture is drawn in them where it lies, so the change from one to the other is not seen. With mip levels, additive like the
  game's. A tile of open sea is a plain one of 128 pixels: smaller ones show a dark edge where they are drawn wide.
- **World map pictures** `TRACK_MAP_JOINED`, `TRACK_MAP_UNLOCK_1_JOINED`, `TRACK_MAP_UNLOCK_2_JOINED`: the least square
  holding Rockport's picture and the extra one, with the career stage's own picture in Rockport's place.

No picture of either game is part of this project or its builds.

### For another HUD

`joined_map::current()` gives a `JoinedMap`: `minimap_at(car)` is the square and the tiles to show for a car, or `None` where
Rockport's own do; the tiles are named by `STEM`. `world_picture(stage)` is the picture of the whole and `world` where it lies.

## Minimap **[built]**

Rockport's picture stays wherever it has the roads round the car. It also covers the hills with the exit and the canyon
road (x -1300..-590, y 900..2640, south of Rockport's coast road) but shows nothing there. Within 600 m of a place it leaves out, the
minimap takes the extra tiles and their calibration, unless they end within the 820 m it can show (along the north coast); the HUD's pieces, masks, blips and arrow work as on Rockport's, and icons stay on
the same circle at its edge. A tile is drawn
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

A race of Palmont has no picture of its own either, so the map shows both cities during it. The Custom look draws the race's
lap on it in white; no place can be picked while a race runs.

## GPS **[built]**

The route is found over the joined network, so a place in the other city or across the bridge is reached as any other.
Its end is a blip on both maps; the Custom HUD draws the route line, which the original HUD does not have.

## Not done

- Buildings and parks are not on the drawn part.
- Palmont has [race and duel markers](palmont-progress.md), but no shops or safe houses.
