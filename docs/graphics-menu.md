# Video options

The Video page starts with the graphics preset, the visual style, the window, the resolution, the frame limit and VSync. Below
them are the sections **Upscaling** (the upscaler, its quality, frame generation, Ray Reconstruction, sharpening, anti-aliasing,
Reflex), **Ray Tracing** (all of it, or reflections, shadows and global illumination one by one) and **Picture** (HDR, motion blur (off, original or modern), sun
shafts, the brightness of the night). Its last row opens **Advanced Graphics** with the quality choices one by one, the
distances, texture filtering, shadows and wet roads, and the sections Picture, Effects, Display and Extras. The last row there opens the
[graphics panel](graphics-lab.md) (F8). Renderer and graphics API choices explicitly say they apply after restarting.
Unsupported renderer features remain hidden: Ray Reconstruction shows only where DLSS and its files can run it.

Anything a player can see or feel in the frame rate has a row here and on a normal page of the panel. Only fine tuning, tests and
second ways to the same value are on the developer pages.

## Presets and quality choices

**Performance**, **Balanced**, **High** and **Ultra** set eight quality choices together: shadows, reflections, local
lights, surfaces, ambient occlusion, world, cars and smoke. They leave taste alone: motion blur, visual treatment,
bloom, vignette, night brightness, road wear and ray tracing stay as they are. A choice reads *Custom* when a value inside it
was tuned in the panel, and the preset row then says *changed*.

Ultra is the standard look itself (`crates/nfsmw-config/src/settings/standard_look.toml`); the lower levels are cuts from it in
`settings/levels.rs`. The Original PC style and the Bevy renderer keep their own budgets.

## New and existing profiles

`Settings::load` puts the standard look under a config file that has no graphics of its own yet. The first save then
writes `graphics_look = 1`, so the profile keeps the look. A file with settings and without that mark is from before the
look: it keeps the old defaults for everything it does not say, so an existing profile shows the same picture as before.
A program that writes the first setting has to put `graphics_look = 1` in the file, and take the look's whole table along
when that setting is inside `appearance` or `detail`. `nfsmw-config` does both (`settings::known::put`), and the
[launcher](launcher.md) uses it. After a change to a level or a preset its `known.toml` has to be written again.

## Names

A setting has the name PC players and modders know it by (ambient occlusion, bloom, vignette, volumetric fog), the same in the
menu, the graphics panel and the launcher; the line of help under it says in plain words what it does. Options of the original
game keep the original's names. Text the player sees is in American spelling. After a rename in the panel, add the replaced
name to `devtools/kit/names.rs`, so the search still finds the setting by it.

## Dimmed rows

Controls stay selectable when their parent is off, but are dimmed and ignore
adjustment. Smoke Quality requires Tire Smoke. Render Scale requires spatial
upscaling; Sharpening (Off, Medium, High) requires FSR 1 or FSR 3. Temporal upscalers own resolution and
anti-aliasing, so they enable Upscale Quality and disable those manual controls.
The active renderer's resolved settings determine availability: a saved DLSS
preference falling back to FSR 1 permits manual anti-aliasing and sharpness.
Its resolution still comes from the saved temporal quality mode, so Render
Scale remains disabled. Values are retained when their parent is disabled.
