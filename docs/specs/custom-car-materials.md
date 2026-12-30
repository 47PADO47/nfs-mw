# Custom car material layers [rewrite]

This enhancement extends Custom Glossy. Original PC arithmetic, authored data,
light rigs, exposure and global sky/ground slider values remain unchanged.
F8 > Lighting > Car material response controls the extension; the saved key
remains `paint_response` so existing profiles retain their choice.
[Layered car paint](layered-car-paint.md) replaces the response of paint, metal and glass while it is on.

## Shadowed diffuse response

Keep direct diffuse lighting unchanged. Combine indirect irradiance with
linear albedo, applying baked occlusion and screen AO as linear energy factors.
Encode the sum of direct and indirect light for the legacy scene pipeline.
The existing artistic rig and SH values remain irradiance intensity controls;
this does not make those inputs calibrated radiance. Zero incident light must
produce black: no fixed ambient floor, lifted exposure or shadow bypass.
This helps retain body colour under shade without erasing panel crevices.

## Explicit material families

Generic renderer surface kinds select separate layers; game-specific code
maps known installed material identities. Unknown materials and lamp lenses
retain legacy response. Only Custom opts in. Do not infer glass from every
material whose name contains GLASS, since headlamp lenses share that wording.

- Glass retains authored tint and alpha, adds neutral angle-dependent Fresnel
  reflection, and increases coverage towards grazing angles. It has no extra
  experimental clearcoat. Existing alpha blend modes remain authoritative.
  Blended panes receive sun shadows at the pane position. The opaque depth behind a
  window must not cut a driver-shaped hole in the highlight. Limit the direct solar
  highlight in the display-referred pass. This is a thin-surface approximation.
- Carbon keeps its installed weave texture. A dielectric base and a smoother
  optional resin coat have independent highlight/reflection widths.
- Bare metal/chrome have coloured conductor reflections and no diffuse lobe.
  Polished chrome, silver and aluminium differ in roughness. Painted rims use
  dielectric paint and an optional coat. Synthetic rim identities stay limited
  to eligible wheel solids, including driving LODs; tyres and brakes are not
  recoloured. Rubber uses rough weak reflection without clearcoat.
- Gloss has a dielectric base and optional smoother coat. Metallic adds a broad
  tinted flake lobe beneath the neutral coat. The flakes displace some diffuse pigment
  and have fine, softly bounded grains in model space. Subpixel variation fades to
  its mean using derivatives. Coloured pigment filters the neutral flake reflection in its weaker channels.
  Neutral silver and the clearcoat keep their existing response. Pearl retains its authored facing-colour ramps
  and adds a broad tinted layer whose strength varies with viewing angle.
  These are artistic approximations, not measured flake/thin-film optics.
- Interior, underside and plastic hubcaps receive corrected indirect diffuse
  lighting without inheriting a glossy coat.

The global clearcoat option remains the coat enable switch. Its per-material
strength attenuates the underlying reflected/diffuse energy. Reflection
brightness scales reflected linear energy independently of angular response.

## Hemispheric floor for converted mod bikes

The 2005 car shader has no ambient term: its light is the sum of three directional lights, so a panel that faces away
from all three is black. The stock cars were authored for that. A bike converted from RIDE 6 is not: its paint is a
clean glossy colour that RIDE 6 lights with a sky and ground, and the same black panels read as dark reflection
patches on its fairings, tank and tail [rewrite]. `GlossyMaterial::ambient_floor` (`libs/blackbox-gfx`, packed into
`lighting.y` of the material block) raises the light of such a surface to `ambient_floor * (fill 1 + fill 2 + rig
ambient)` with a `mix(0.6, 1.0, n.z * 0.5 + 0.5)` hemisphere weight (+z is up), as a `max` of the existing light, so a
surface the fills already light is unchanged and a black rig stays black. Day and night follow the rig: the world's
fills are its authored ambient, and the night factor is applied after. The game sets it only for bikes
(`nfsmw_data::car::mods::bike::is_bike`), 1.2, in Custom and in both Original shadings (there it floors the
per-vertex light of the original arithmetic; the shadowed original family also keeps 55 percent of the diffuse in
shadow, `MOD_CAR_SHADOW_FLOOR`, because it gates the whole diffuse light by the shadow and the side of a bike the sun
does not reach would stay black). It is zero for every other car, so the stock cars and the 2012 cars
render as before. The Bevy backend ignores it. Evidence and renders: [RIDE 6 materials](formats/ride6-materials.md#panels-that-face-away-from-the-lights).

## Probe filtering and matte compatibility

Generate two views of the same bounded 64-pixel, seven-level filtered cube:
the existing encoded average for the tuned matte response, and linear-light
averages for the new layers. Decode before accumulation in the second view.
Original and legacy materials retain the unmodified raw source cube.
Both views share dirty/source replacement/restoration handling and a compute
dispatch. Storage is about 0.5 MiB. The new layered family adds filtered lookups;
no claim of free rendering cost is made. Compute-limited devices use legacy.
The earlier matte roughness (0.52), coat strength (0.25) and reflection filtering
stay intact; corrected indirect lighting also applies to matte.

## Evidence and validation

Installed material names and constants are read through the existing readers
[file]. Layer selection and tuning are enhancement choices [rewrite].
Mathematical reference: [Filament material theory]
(https://google.github.io/filament/main/filament.html), sections 4.2, 4.4, 4.9,
5.3 and 5.6. Equations are independently implemented; no code is imported.

Validate both native backends: zero-light black, indirect colour retention,
unchanged direct diffuse, linear probe energy, glass tint/grazing response,
coat isolation, stable flakes, distinct paint layers, legacy toggle restoration,
and Original family pixel equality. Installed tests must verify material and
surface routing, paint preview validation and resource lifetimes. Compare matched captures
in sunlight and shade. Outdoor probes cannot establish complete tunnel/weather
lighting parity or compensate for missing environmental illumination.

## Coloured body chrome

Custom chrome body paint uses `TintedChrome` independently of bare-metal `Conductor`
rims, trim and brake discs. Its reflection F0 mixes 60% linear composite skin colour
with the neutral metal baseline; bare metal retains its 35% mix. The body finish reads
the paint/vinyl texture before authored diffuse ramps, which can be black on chrome.
There is no added diffuse pigment layer: selected colour and vinyl contrast modulate
the conductor reflection. Original PC shading and disabled material response retain
their existing equations. GPU coverage checks saturated colours with zero authored
diffuse, composite stripe contrast and the absence of invented light in a black probe.

Enhanced paint projects its sharp coat using the coat roughness. The pigment still samples the
broader environment lobe. Normal changes within a pixel widen the coat highlight. Coloured
metallic pigment filters more of the neutral flake return when direct sun is weak.

Painted wheel groups retain the selected pigment and angular ramps. Groups authored as
polished chrome take a narrower highlight and gunmetal groups take a wider one. A wheel
with only one paintable group has one finish; no lip or barrel geometry is inferred.

With enhanced wet surfaces, accumulated dampness adds an exterior dielectric film to body
paint. Coverage is strongest on upward-facing panels. Model-space beads perturb the film
normal at close range and fade as they become smaller than a pixel. Showrooms use dry paint.

Enhanced wet satin scatters the continuous film reflection. Resolved beads can catch sharp reflections above that film. Two object-space bead sizes fade with projected size. Gloss, chrome and matte wheel rows retain distinct finishes. Matte powder uses a broad, finely textured highlight fixed to the wheel.

Surface rain leaves small beads pinned. Larger drops run along the panel under gravity and vehicle-relative airflow, leaving short trails. Exterior glass samples the changed reflection at its normal opacity, before exterior lettering. Wetness and runoff use the weather simulation clock. Painted wheel grain is fine and concentrated in highlights.

Larger drops gather and release in bursts along irregular downhill paths. Moving drops leave a tapered wake among clustered fine beads. Meandering tracks are informed by [Tatarchuk and Isidoro](https://advances.realtimerendering.com/s2006/Tatarchuk-Rain.pdf). Painted metal reflects a broad band of surrounding light, with filtered grain at two scales.
