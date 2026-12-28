# The safe house's Blacklist board (Custom look)

The safe house has a wall with the Blacklist chalked on it (`CRIB1_BLACKLIGHT` in
`FRONTEND/PLATFORMS/CAREER_SAFEHOUSE.BIN`, a quad of 3.9 by 2.6 m). In the original it is small, far away and always the
same. Under `ui_style = "custom"` the wall shows the career's own standing, and the camera goes to it while the
Blacklist is the highlighted row of the safe house menu. Everything here is **[ours]**; the original and the remastered
looks keep the game's wall and camera.

## 1. What is on it

- One line a rival, 1 at the top to 15 at the bottom, where the game's own list has them: the rank, the name, the street
  name in capitals and the car, from the language's `BLACKLIST_RIVAL_<nn>_NAME`, `_AKA` and `_CAR`.
- A beaten rival (`RivalState::Beaten`) is struck through and written a little fainter. The current one (`current_bin`) has a ring
  round the rank and two lines under the name in coloured chalk. With everybody beaten every line is struck through and
  nothing is ringed.
- Without a career, or without the names, the wall keeps the game's picture.

## 2. How it is drawn (`frontend/blackboard`)

- **The wall.** The game's picture, read from the player's install, with its writing wiped off: a pixel lighter than the
  middle of its surroundings becomes that middle. It is enlarged to 3072 by 2048, gets a concrete's grain
  and pores, and is darkened by up to 38 % under the writing, so that the chalk stands out. No picture is shipped.
- **The hand.** `letters.rs` has every character as the strokes that write it. Each letter is turned, bent, sized and
  spaced a little differently, from a seed per line, so the same list always looks the same.
- **The chalk.** `chalk.rs` lays the strokes down with a wandering pressure and lets the wall's grain decide where the
  chalk catches; a thin haze of dust lies round it.
- **When.** Ahead of the visit (`shelf.rs`): on a worker thread as soon as a career is loaded under this look, and again
  within a second of a change of the standing, on the road as well as in the menus. The finished picture (32 MiB) waits in
  memory until the safe house takes it. The player must never see the wall change. The room shows at once, with the wall
  out of the picture, and the camera waits for an unfinished board before it sets out, for at most 0.8 s. After that, and
  without a career, the wall has the game's picture. The drawn picture takes the place of the game's through `redirect_texture`, so the room's
  light, its reflection and its shadows treat it as the wall it is.

## 3. The camera (`frontend/camera_board.rs`)

- The row has to stay highlighted for 0.22 s, so a quick scroll past it moves nothing. The way there and back is one
  critically damped spring: it can turn round at any moment without a jolt.
- The eye goes along the car's side, 1.4 m clear of the widest cars, and turns in to the wall past the nose.
- At the board the whole list stands to the right of the menu: the distance and the angle come from the window's shape,
  from 16:10 to 32:9. A 4:3 window stops at 6.5 m, where the end of the longest lines is under the edge.
- The room is too dark to read a wall in, so a warm lamp over the board (`BoardWalk::lamp`, a local light without a shadow)
  comes up on the way there and goes out on the way back.
- The Blacklist screen opened from the row keeps the camera there.
