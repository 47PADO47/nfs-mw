# Texture streaming

The shared sets of the world (`V`, `X`, `Y`) load once when the world opens and stay for the whole drive. With large replacement
textures they are gigabytes of video memory, although most of what wears them is far from the car. Each big texture of these sets is
therefore loaded **coarse**, without its one or two finest levels, and gets those only while something that wears it is near.
This is not a quality setting: a texture has every level the screen can show, at every distance.

Map tiles are not part of this. They come and go with the car, whole.

## What is read

`nfsmw_data::world::coarse` reads a shared set without the finest levels of its big textures and notes where in the file they are
(`FinerLevels`). A texture gives up at most two levels, and only until 192 KiB are left. It must be DXT1, DXT3 or DXT5.
`texture_stream::may_coarsen` says which textures of the game qualify: those with the name prefixes of buildings, roads, terrain,
trees, signs and other placed scenery. The sky, effects, lights and textures the code looks up by name are always whole, and so are the
frames of an animation, which are drawn in place of another texture.

The textures of mods (`[[texture]]` entries and texture packs) follow the same rule. A picture stays in memory without its finest
levels (`nfsmw_data::world::Picture`), and those are read from the mod's file again. A picture that is not in its file as the renderer
needs it (a PNG, a compressed pack, a lazy file) keeps its levels in memory; it still saves video memory. The game's own textures that a
set replaced are kept the same way.

A renderer that cannot change the levels of a texture gets whole textures (`RenderBackend::resizes_textures`). The mods and a world can be read
before there is a renderer to ask, so a game with a window reads coarse from the start, and a renderer that turns out not to do this gets
the missing levels put back when the textures are uploaded.

## When the finest levels are needed

A loader thread measures for each model how many metres one repeat of each of its textures covers (`texture_stream/spans.rs`). When a
section is placed, its objects become a short list of places where each streamed texture is worn (`uses.rs`).

The finest level of a coarse texture is enough where one of its texels is smaller than a pixel. That distance is

    metres per coarse texel x pixels per radian x 2

The factor 2 is for temporal upscalers, which sample one level finer. The mean stretch of a texture over a model is raised by 1.3 for
the triangles that stretch it more. The distance follows the picture's height and the field of view.

Every 6 m, and when the resident world changes, the stream compares this with where the camera is:

- 130 m before the finest levels could be seen, they are asked for, nearest first. A thread reads them.
- 260 m beyond that point they are given back.
- While a story scene plays or is about to, the places its camera reaches in the next 3 s are known, and so is its lens: a
  long one shows the fine levels from several times as far. What shows there is asked for right after what shows now, and
  nothing waits for it.
- The world counts as loaded only when nothing in sight lacks them, so a loading screen never ends on a coarse wall.

At most 2 MiB per frame are written while the world is shown, and 8 MiB while
something in view, or in view at one of those places, lacks its finest levels.

## How a texture changes size

`RenderBackend::begin_texture_resize` makes a texture of the new size and copies the levels both have on the GPU. The missing rows are
written into it over several frames, and `finish_texture_resize` then puts it behind the same handle, in every material and for ray
tracing, between two frames. Nothing is drawn half written.
