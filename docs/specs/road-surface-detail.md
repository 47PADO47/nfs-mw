# Road surface detail, road variation and road paint

Independent enhancement of the native renderer; not original-game parity. Three F8 options on the Materials tab, all
off by default and saved with the appearance lighting: **Asphalt detail**, **Road variation** and **Road paint
material**. With all off, no new shader arithmetic runs and every pixel is as before. The original road textures keep
their colour, cracks, patches and markings; the options only add to them.

## Measured inputs

**[verified]** on the stock `TRACKS/STREAML2RA.BUN` of an unmodded install (all map tiles, first scenery LOD, normal-
mapped groups of effect 1 and 3), with a private diagnostic that is not part of the repository.

- **Strip mapping.** On the lane strips (`TRNS_ALL_LA_PAVEMENT*_Y`, `LB_PAVEMENT*_N`, `LB_PAVEMENT*_W`,
  `LZ_PAVEMENT*_W`, `LZ_PAVEMENT*_Y`) one unit of the texture's u spans **4.00 m across the road** (median and
  quartiles 4.00 m of the per-triangle UV Jacobian; 5th-95th percentile 3.7-4.8 m) and one unit of v **40 m along
  it**. Strip vertices sit on whole values of u (median share 100 %), and a group covers one or two units of u. So u
  runs edge to edge across exactly one 4 m lane, and the 128 texels across a strip are 3.1 cm each (1024 along, 3.9
  cm each). The exceptions are the wide intersection strips (`LW_PAVEMENT*_I`, about 10 m per unit and fractional
  edges) and the crosswalks (`LZ_PAVEMENT*_P`, 4 m across but 16-32 m along).
- **Paint colour.** In the display-encoded diffuse of the marking strips the darkest channel of asphalt stays below
  0.33 (99.9th percentile 0.32); white paint reaches 0.45-0.68. Yellow paint has red and green 0.2-0.4 above blue,
  asphalt at most 0.06 (99th percentile of the plain strips). Paint is not in a separate texture: it is painted into
  the strip, in fixed texel columns (2-4 of 128 for the edge and centre lines) or bars (crosswalks).
- **Reflectivity mask.** The diffuse alpha (the authored reflection mask) of paint averages 0.3-0.5, like or above
  the asphalt around it (0.2-0.25), so wet paint takes part in the wet road response.

## Which materials

Only normal-mapped world materials (`Shading::WorldNormal`) with an identified diffuse texture take part. The game
classifies each group by the **diffuse identifier its solid names** (`scenes/world/materials/road_surface.rs`), so a
texture mod that replaces the picture under the same identifier keeps the classification:

| Class | Diffuse textures |
|---|---|
| Asphalt | `TRNS_ALL_LAB_PAVEMENT*_`, `LB_PAVEMENT*_N`, `LW_PAVEMENT*_I` |
| Marking (asphalt with paint) | `TRNS_ALL_LB_PAVEMENT*_W`, `LZ_PAVEMENT*_W`, `LA_PAVEMENT*_Y`, `LZ_PAVEMENT*_Y` (hazard stripes), `LZ_PAVEMENT*_P` (crosswalks) |

Sidewalks, the grass-to-pavement transitions (`TRNS_GRASSA_LC_PAVEMENT`), concrete, the prelit fallback and every
other material are left as they are. The renderer receives the class as `NormalMaterialDesc::surface`
(`RoadSurface`) and uses it only while an option is on.

## Asphalt detail

A world-space detail field adds close-range relief and roughness variation to both classes:

- **Field.** A 512 x 512 tiling field (`assets/road/asphalt-detail.png`): the height and roughness of Poly Haven's
  CC0 "Asphalt 03", high-passed so nothing broader than about 4 cm remains (provenance and bake in that folder's
  README). The renderer derives slopes from the height (central differences across the wrapping edges) into a
  mipmapped signed RGBA8 texture: slope x and y, roughness offset, height. Zero is the mean, so the field is high-pass
  by construction and the texture of a renderer that was never given a field is flat.
- **Mapping.** World x and y divided by the **tile size** (default 1 m, 0.25-4 m; the source covers 2.05 m). The
  field does not follow the strips' UV: one field covers every lane, strip seam and texture family alike.
- **Hex tiling.** A triangular lattice of 2.5 points per tile repeat. Each point turns the field by its own random
  angle and shifts it by a random offset; the three points around a pixel each read the field (three filtered reads
  with the pixel's turned derivatives) and the turned slopes turn back. Their barycentric weights, cubed and
  normalised, blend the zero-mean reads divided by the weights' length (variance-preserving), so neither the repeat
  nor the cell seams show and the blend does not flatten the relief.
- **Normal.** The world slope tilts the tangent-space normal along the surface (its components along the tangent and
  binormal), scaled by **strength** and the fades. Strength 1 is the field as stored; its 4 mm texels keep an RMS
  slope of 0.083, where the photographed surface has 0.149 at 2 mm and 0.206 at 1 mm, so the default is 1.5 (0-3). The authored normal map, its parallax relief and
  the colour are unchanged. With parallax relief on, the field's lookup moves by the same world distance the
  relief moved the authored textures.
- **Roughness.** The field's roughness offset is added to the material roughness, clamped to 0.3-1. It shows only
  with Roughness-based world highlights.
- **Fades.** The detail fades to nothing (1) between 4 and 24 detail texels per pixel (area footprint; anisotropic
  filtering already covers a pixel's long axis), (2) between half and all of the **fade distance** (default 30 m,
  5-120 m), and (3) on geometry steeper than about 18-37 degrees, where a top-down projection would stretch. The
  slope variance finer than a texel (0.206^2 - 0.083^2 = 0.0356 at strength 1) always widens the highlight's GGX
  alpha squared, and as the field fades its own mean squared slope (0.0069) is added too, so the average gloss stays
  the same. The existing World highlight anti-aliasing sees the detailed normal and widens
  highlights where it varies within a pixel. The mipmaps average slopes, so distant relief also flattens in the
  texture itself.

## Road variation

Every lane drawn with the same strip diffuse looks the same, and each strip repeats every 40 m along the road; a
texture cannot change that, so the shader adds world-anchored changes to road materials (both classes, and masked
strips). It uses value noise (the wet surfaces' lattice hash with smooth interpolation; no texture) at the **size** L
(default 40 m, 10-120 m), scaled by **strength** s (default 0.75, 0-2; 0 is off). Where it is on a lane strip comes
from the UV Jacobian of the pixel: **lane** where one unit of u is 4 m (±0.3 m, out by 0.6 m; "Measured inputs"),
**crossing** where such a strip is not 40 m long per unit of v (crosswalk and stop-line strips, ±4-8 m), **junction**
where one unit of u is about 10 m (the intersection strips), and the road's **curvature** from the turn of the tangent
per metre. Bands across the lane fade once a pixel covers 2-8 % of its width; noise octaves fade once a pixel covers a
tenth to a quarter of their size.

**Mean-zero by construction.** The diffuse is display-encoded, so a field x about its mean scales linear light by
`1 + x` through the encoded factor `(1 + x)^(1/2.2)`. Every brightness field is centred: the grime patch field less
its mean (0.203), the lane cross-section `path - 1.2 centre` (the wheel-path bands cover 0.24 of a lane and the centre
band 0.20), the oil drips less their lane mean. A synthetic road averaged over twelve 200 m places moves by about
-1 % in linear light (GPU test, limit 1 %). One view sees only a few of the largest patches, so the weights are small
enough that its own average stays near: measured road luma, off to on at the default, with the procedural CC0 set
C and the AI-enhanced set B at the day-close pose (`cam 2095.0 851.0 133.7 330.0 -24.0 70.0`), I16 (`cam 996.5 1727.9
157.0 125.5 -24.1 54.0`) and the tollbooth (`cam -448.4 2439.2 248.4 153.7 -24.4 54.0`): +1.5, +1.7 and +1.0 % (C);
+1.3, +1.6 and +0.9 % (B); in linear light +1.8 to +3.7 %. At a size of 29 m the same views move by -0.5 to -1.7 %:
the sign is the place's, not a bias.

The always-on terms (on asphalt, not paint):

- **Tone.** Octaves of L, L/3 and L/9 with weights 0.2, 0.35 and 0.25 about their mean scale linear light by
  `1 + s (0.4 tone - 0.2 grime)`; grime is `smoothstep(0.6, 0.8, noise(L/4))` less 0.203.
- **Warm/cool.** A field at 0.7 L moves red and blue in opposite directions by up to 5 % in linear light.
- **Gloss.** A field at L/3 and the grime move roughness by `s (0.08 gloss + 0.05 grime)` and scale the specular map
  (sun highlight and wet reflection mask) by `1 - s (0.5 gloss + 0.3 grime)`. With Asphalt detail on, a field at
  L/5 scales the detail strength by 0.3-1.7.

Sub-controls (all on by default while Road variation is on):

- **Wheel paths.** On lane strips, two bands at u 0.27 and 0.73 (each 0.12 of the lane) polished: 5 % lighter in
  linear light and roughness -0.08; the centre band (0.20) darker by 1.2 times that, so the lane keeps its mean;
  varied along the road by a field at L/2.
- **Paint wear and dirt** (on paint, see the mask below):
  - Stretches fade or stay crisp (a field at L/6): worn paint moves up to 60 % of the way to a dark grey of 0.36 times
    its luminance (the asphalt under it) in 0.35 m spots; crisp paint is up to 8 % brighter.
  - **Where tyres go:** paint on a lane strip in the two wheel-path bands (crosswalk bars, hazard stripes and stop lines
    that cross the lane) wears up to 0.8, varied along the road; lines within 0.15 of the strip's edges (edge and lane
    lines) are scuffed up to 0.4 in 6 m stretches where cars cross.
  - **Dirt:** grime spreads over the paint (towards a brown grey, up to 60 %): 0.6 near the strip's edges (the gutter),
    falling to nothing a quarter of the way in (the crown), plus 0.4 of the grime patches.
  - **Cracks through the paint:** where the authored normal map tilts by 0.15-0.4 (a crack), the paint darkens by up to
    45 %.
  - **Ghost lines:** in some 15 m stretches of lane strips, an older marking 0.05 of the lane (20 cm) to one side: the
    diffuse is read once more there and its paint, where the pixel is asphalt, blends in at up to 15 %.
- **Oil, tar and rubber:**
  - Oil drips in the lane-centre band (a 1.5 m patch field, varied at 20 m), darker by 30 % in linear light and
    roughness -0.12, centred over the lane; on a wet road the water film's highlight and reflection over oil take a
    thin-film colour: an oil layer of refractive index 1.47 and 300-800 nm (a 0.6 m field) gives the optical path
    `2 n d cos θt` per red, green and blue wavelength (650, 532, 450 nm) and the interference `0.5 + 0.5 cos(2π path /
    λ)`, mixed in by at most half of oil × dampness.
  - Tar-sealed cracks and fresh patches: asphalt darker than 0.07-0.13 (display luma) is glossier: roughness -0.15
    and specular +60 %; its colour is not changed.
  - Tyre rubber where cars wait: on crossing strips in the wheel paths and lane centre, and over junction strips, 3 m
    patches darken by up to 25 %.
  - Skid marks: in a share of 12 m cells (6 %, up to 36 % on curves turning 0.005-0.03 rad/m) two 20 cm tracks 1.6 m
    apart (0.4 of the lane) at a random offset, broken by a 4 m field, darker by 30 % and roughness -0.06.
  These are deliberate darkening and are not centred, apart from the oil.
- **Fallen leaves** (procedural, no texture or external asset; the shapes, hues and placement are this spec's own). A
  world grid of 16 cm cells, each leaf at a random place in its cell's middle half, so a pixel needs the 2 x 2 nearest
  cells. A cell holds a leaf with a chance of 0.9 times where leaves gather times a 30 m patch field
  (`smoothstep(0.2, 0.6, noise)`): on lane strips the strip's edges (full within 0.04 of an edge, none from 0.2) plus a
  quarter in the lane centre, none in the wheel paths; 0.6 on intersection strips; 0.3 on other road. An edge counts
  fully where no line is painted along it (kerb, gutter), 0.4 along a painted lane line (traffic sweeps it), and not at
  all along a yellow centre line (read from the full-size diffuse 2.5 and 4 % in from the edge; for a strip with a
  declared paint mask, from its alpha). The leaf: an almond outline (half width `0.42 (1 - x^2)^0.8 (1 + 0.25 x)` along
  its axis), 12-22 cm long, any turn, a hue between dark brown, brown, ochre and dull green taken 40 % towards grey
  (weathered), at 0.75-1.25 of the luma of the asphalt under it (at most 0.3), a midrib 30 % darker, a soft contact
  shadow up to 20 % darker just outside its outline; curled up at the edges with a crease along the midrib (normal);
  roughness -0.1 dry, -0.4 wet; 28 % darker when wet. The asphalt where leaves may lie is lifted by their expected
  darkening (leaf luma difference and shadows, about 0.4 of a cell's area per leaf), so the road keeps its mean: the GPU
  test of ten 3 m lane edges moves by about -1.1 % in linear luminance. Edges are antialiased by the pixel footprint,
  and the layer fades out between 2 and 6 cm per pixel (about 5-25 m away at 4K, depending on the angle), so it does
  not shimmer. Placement has no knowledge of trees; the patches stand in for it.

  A replacement set may add an RGBA texture named `ROAD_LEAF_ATLAS` (512 x 512). Put eight transparent cutouts
  in the top two rows of a 4 x 4 grid, with an eight-texel transparent margin inside each cell. The native renderer
  scatters these smaller, independently rotated cutouts in the same regions. Straight display RGB carries the
  pigment and alpha carries coverage. The renderer premultiplies before filtering. The other sets use the
  procedural leaves. Both appearances use the existing Fallen leaves switch.

## Paint mask channel

A replacement road texture can say exactly where its paint is, so that the paint response does not depend on paint
being bright and clean, and can carry its own shine. This is the contract for texture authors (revision 2: adds the
shine map).

- **Where.** The **alpha channel of the replacement diffuse** of a road strip. The diffuse is the only map unique to a
  strip: its normal map (slot 1) and specular map (slot 3) are shared with other strips of the same family (for
  example `TRNS_ALL_LA_PAVEMENTB_Y` 961C1AEF and `TRNS_ALL_LB_PAVEMENTB_W` 28D1CBEE share normal 21C5161C and specular
  10F7A61E), so a mask there would paint every strip that shares them. Specular alpha and normal alpha (the parallax
  height) are therefore not used.
- **How it is declared.** On the `[[texture]]` entry of a replacement set (`docs/modding/api-replace.md`) that
  replaces the strip's diffuse: `alpha = "paint"`. The default, `alpha = "authored"`, keeps the stock meaning. Only
  the entry that wins a conflict for the target counts.
- **Encoding.** 0-255 (0-1) linear coverage, not gamma-encoded: 0 asphalt, 255 full paint, values between for
  antialiased edges and partly worn paint. Use straight (not premultiplied) filtering for the mip chain. The file
  needs an alpha channel: BC2, BC3 or RGBA8 DDS or an RGBA PNG (`format = "auto"` keeps it, `"bc3"` forces it);
  BC1 has none and reads as full paint everywhere, so do not declare BC1.
- **What it replaces.** In the stock strips the diffuse alpha is the authored reflection mask. A declared texture no
  longer has one: the shader uses 0.25 on asphalt and 0.45 on paint (the stock strips' averages, mixed by the mask)
  wherever it reads that mask (the original projected reflection, the wet surfaces and the output alpha). This holds
  whenever the texture is drawn on a road material, with the F8 road options on or off, because the alpha is no
  longer a reflection mask.
- **Shine map (optional, with or without the mask).** As the strip's specular map is shared, the entry can name the
  strip's own: `shine = "NAME"`, where NAME is a texture the same set adds (`[[texture]] name = "NAME" file = ...`).
  Its RGB takes the place of the specular map for that strip only, in the strip's own UV: the highlight colour and
  amount as in the stock specular maps (display-encoded RGB; BC1 is enough; any size, the diffuse's layout is
  simplest), and its red channel scales the reflection and the wet film (times the stand-in mask above, as the stock
  shading multiplies the specular red by the diffuse alpha), so per-pixel shine and wetness come back. Without
  `shine` the shared specular map stays. The added texture must be in the same set; if it is not resident when the
  strip's material is made, the shared map is used.
- **Example.**

  ```toml
  [[texture]]
  target_hash = 0x961C1AEF
  file = "REPLACE/ROADS/961C1AEF.dds"        # RGB colour, alpha = paint coverage
  alpha = "paint"
  shine = "ROADS_961C1AEF_SHINE"

  [[texture]]
  name = "ROADS_961C1AEF_SHINE"
  file = "REPLACE/ROADS/961C1AEF_shine.dds"  # RGB = specular colour and amount; red also = reflection/wetness
  ```

- **What uses it.** Road paint material and Road variation's paint wear, dirt, crack response and ghost lines read the
  mask instead of the colour test, on any road material (asphalt or marking class). The colour is free: paint may be
  grey, dirty or faded. Raised markers need the line to be yellow in colour and painted in the mask.
- **Fallback.** Without `alpha = "paint"` (the stock install, the AI-enhanced set B, every other texture mod) nothing
  changes: alpha is the reflection mask and paint is found by colour (below).
- **Oil and tar.** No channel; they come from shading heuristics (Road variation). Leave oil and tar in the colour, and
  their gloss in the shine map.

The class and the shine map of a material are decided when the material is made; a replacement set switched in the
menus with the world open applies to newly streamed sections.
## Road paint

On Marking materials a paint coverage is derived per pixel from the diffuse: `max(white, yellow)` with
`white = smoothstep(0.34, 0.44, min(r, g, b))` and
`yellow = smoothstep(0.10, 0.18, min(r, g) - b) * smoothstep(0.30, 0.40, max(r, g))`, thresholds from the measured
colours above. On paint:

- **No aggregate.** The asphalt detail is scaled by `1 - paint`.
- **Smoother.** Roughness moves towards 0.70 (never rougher than the material).
- **Wet.** In the enhanced wet surfaces, paint holds a continuous film: the wet sheen moves 70 % of the way to 1
  (sharper, brighter highlights and reflections), and water darkens paint at most to 92 % instead of the asphalt's
  58-72 %, as paint is not porous.
- **Retroreflection.** Road paint carries glass beads that return light towards its source. EN 1436 gives the
  coefficient of retroreflected luminance of dry white markings as about 0.15-0.3 cd m^-2 lx^-1, which equals a
  white diffuse surface lit head-on and is many times what a diffuse surface lit at a headlight's grazing angle
  gives. Each local light adds `colour * cone * falloff * shadow * lobe` to the paint, without the cosine of diffuse
  light, where `lobe = exp(-(1 - L.V) / (1 - cos 4 degrees))`: only a light seen from near its own direction (the
  car's own headlights) contributes. The sum is scaled by **retroreflection** (default 1, 0-3) and by
  `mix(1, 0.35, dampness)` (water floods the beads), compressed like the other local light terms, and multiplied by
  twice the paint colour and coverage. Lights are walked again only on paint pixels.

## Raised markers

A sub-control of Road paint material (on by default while it is on). Raised pavement markers (Botts' dots): cube-corner
reflectors 10 cm long and as wide as the line, 2 cm high, on lane strips, where a yellow line runs along the strip's edge
(within 0.12 of it). They are placed in v, a whole number per v (5 on a 40 m strip, so every 8 m), halfway between whole
fifths, as the strips' segment seams (where the line often jogs or breaks) fall on the fifths; v times the pixel's
estimate of metres per v would scatter them by metres far down a road, where v is in the hundreds. A marker needs the
line to be yellow, on average, at its place across the strip at the marker and 0.4 and 0.8 m before and after it (worn
gaps and specks allowed), and no yellow 35 cm to both sides of it (not a wide hazard stripe at a shallow angle); for a
masked strip the yellow must also be painted. Seen at a grazing angle its 2 cm faces hide `0.02 / tan(elevation)` of
road behind it (at most 0.6 m), and its length on screen grows by that, so it does not vanish from car height. It is
amber plastic (0.80, 0.62, 0.12) with roughness 0.35 and a dome normal (tilting along the road up to 0.35), its ends
antialiased by the pixel footprint. It retroreflects like paint with 200 times the gain (a marker is rated at a few
hundred mcd/lx, tens of thousands per square metre, against 100-300 mcd/m2/lx for beaded paint), over a lobe 9 times
as wide (about 12 degrees, for the gap between a game camera and the headlights) and compressed less, and water does
not reduce it, as it stands above the film.

Known limit: in game the markers are placed and drawn, but at night they do not yet stand out. Measured at a bumper
camera pose, the headlight sum the retroreflection sees at the markers times the gain stays below 1, so they read as
small amber dashes no brighter than the headlit paint. The local-light sum at grazing marker pixels (cone, falloff or
shadow visibility) needs a look before the gain can do its work.

## Looks

The roads of each place have a **look** (`RoadTraits::look`, `RoadLook`): factors on what the options say, so one set of options
serves cities of different styles. Look 0 is Rockport's, all ones, and takes the options as they are. Look 1 is Palmont's
(`materials/road_surface/palmont.rs` lists Carbon's textures by stored name): 0.3 of the leaves, 1.3 of the stains, 1.5 times the
chance of a skid mark and 0.8 of the tone. Mods change a look or add one (`roads/`,
[modding/api-roads.md](../modding/api-roads.md)); four fit. An amount can be a setting of the mod, read every frame.

- **Rows.** Four rows of the lighting uniform per look (`road_rows.rs`): tone, wheel paths, worn paint, stains; skid marks, leaves,
  detail, brightness; the tint of the join; the join. The material's uniform carries the number of its look and whether it is concrete.
- **Layout.** Measured on Carbon's city: its strips are 4 m by 40 m as Rockport's, some of the motorways' 5 m and of the squares' edges 6 m;
  crossings repeat every 8 m; junction squares are 20 m. For a look other than 0 a lane is 3.4 to 6 m a unit of u, a crossing less than
  12 to 20 m a unit of v, and a junction 9 to 24 m both ways.
- **Paint.** Carbon's plain concrete reaches 0.58 in its darkest channel and 0.14 of yellow, above look 0's thresholds. Its white lines
  reach 0.76 or more and its yellow ones 0.36, so the other looks ask for 0.55 to 0.68 and 0.17 to 0.27.
- **Concrete** shows the asphalt's grain at 0.35 of its strength and has the dry roughness of a sidewalk.
- **Join.** The exit from Rockport's highway, the canyon road and the bridge carry Palmont's textures. Their look runs from look 0's at
  x -640 to Palmont's at x -3500, together with a tint that brings the asphalt to the colour of Rockport's at the start.

Look 0's material, thresholds and layout are the ones from before looks. `a_look_changes_its_own_roads_only_and_joins_the_first` checks
that giving other looks leaves its pixels alone.

## Off state and cost

- All options off: the lighting uniform's three new rows are zero, `shade` skips every new branch on a uniform value,
  and the detail texture is bound but not read. Material classification is computed on the CPU in every case.
- Detail on: three filtered texture reads and three sine/cosine pairs per road pixel; paint on: one extra walk of
  the local light list on paint pixels only. Measured at 3840 x 2160 native on an RTX 5070 Ti (Vulkan, hardware RT
  on, a bumper view with road over half the frame, 20 s each): frame time p50 by day 11.10-11.15 ms off, 11.34 ms
  detail, 11.45 ms both; at night 11.31-12.09 ms off, 11.61 ms detail, 11.45 ms paint, 11.59 ms both. That is at most
  about 0.3 ms, within the spread of repeated off runs. Memory: 1.4 MiB for the detail texture and its mips.
- The detail texture is one more sampled texture of the normal material group (binding 16). The ordinary pipelines
  stay within the 17 per stage the renderer asks for; the Vulkan wet-road RT pass, which adds its scene's two
  textures, asks for 18, and hardware RT stays off on an adapter that has fewer.

## Limits

- The detail is one field for all asphalt: it does not follow the age, patching or wear the strips paint.
- The paint mask comes from colour, so a texture mod with very different paint colours needs other thresholds.
  Replaced pictures of the 2012 content mod keep paint and asphalt brightness close to the stock strips.
- Retroreflection uses the local light list (headlights and lamps that the renderer turns into local lights) and
  is a one-bounce estimate; it is not a measured bead distribution, and the observation angle of a chase camera is
  larger than a driver's.
- Not drawn in reflections, RT hit shading or the prelit fallback.

### Modelled pavement reflectors

A scenery model can use an added texture named `ROAD_STUD_OPTICS`. Its bright insert returns light from local
headlights toward the viewer through the existing beam, falloff and shadow calculation. The darker housing stays
diffuse. This applies to meshes independently of the procedural paint markers. The observation-angle lobe is an
artistic approximation. An asset can supply a housing, a clear insert and an amber insert in the same texture.
