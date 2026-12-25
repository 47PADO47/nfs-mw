# Custom HUD: the police camera

What the Custom look draws over an arrest scene, and over the few other scenes the original shows through a patrol car's
camera, in place of the package `BUSTED_OVERLAY.fng`. When it is up, what its line says and when it flashes is unchanged
and specified in [../busted-sequence.md](../busted-sequence.md) (sections 6.1 and 10.2). Slot `BustedOverlay` (11),
`custom/police_camera.rs`.

## 1. The picture

Everything of the original is there, in the same time:

| Part | Look | Time |
|---|---|---|
| the picture | soft dark edges, a fine grain, a faint band and a thin line rolling down | 5.2 s and 5.6 s a pass |
| corner marks | in the corners of the safe area, the lower ones over the news line | |
| `REC` | top left, with a red light | blinks every 1.2 s |
| the camera's name | top right, the game's two lines | |
| the news line | a dark strip with a blue rule over the whole width of the window; its text crawls from the right edge to off the left | 9.6 s a pass |
| `BUSTED` | on a tile before the news line, which passes behind it; only in an arrest | |
| the flash | the whole window lights when the scene fires it | 0.24 s |

## 2. Rules

- It is drawn while the rest of the HUD is hidden, as the scene hides it (`hud/plugin.rs`, `hud/custom_feed.rs`), and at
  full strength whatever the HUD's opacity is.
- Each showing starts afresh: the line is written once, as the arrest closes the chase, and each message of the scene counts
  once (`police_camera/memory.rs`).
- With motion reduction the line stands still and is fitted to the width, nothing rolls or blinks, and the flash is faint.
- Remastered keeps the original package.

Fixture: `--hud-scenario busted`.
