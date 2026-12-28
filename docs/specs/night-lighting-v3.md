# Night Lighting V3

These enhancements run in the native renderer. The game reads the lamp geometry and
rain textures from the installed game. The F8 lighting panel has three controls under
**Night Lighting V3**, enabled by default in the game.

## Streetlamp flares, rain and haze

The visible light follows the triangles of each recognized lens. Only the spotlight
that illuminates the road uses the downward offset for shadow clearance. The glass
alignment remains in effect when the optional flares are off.

An upright streak follows the projected light. A faint internal reflection moves
across the opposite side of the image. Both fade at the edge of the view and sample
depth at the source so a wall can hide the entire effect. The camera effects stay
out of reflection captures.

Nearby powered lamps tint falling rain. The extra mist stays within 3.5 metres of
downward lights and fades with distance. Local scattering fades near the camera so
passing a lamp does not brighten the whole view. The fog strength control still sets
the overall gain.

## Headlight flares and tail glow

Working headlights get directional glare that fades with distance and viewing angle.
Tail lights get a red halo. Glossy paint picks up compact highlights from local lights.

## Road drainage and puddles

With enhanced wet surfaces enabled, water collects in uneven patches along wheel
paths and road edges. Wet asphalt stretches lamp reflections toward the viewer.
Deeper pools hold sharper highlights and drain more slowly. This affects rendering
only. Tire physics and the world-space spray approximation remain unchanged.

The thin film between pools can carry a lamp highlight even without a geometry
reflection. Its anisotropic GGX profile follows the projected view direction.
The film smooths the fine grain while larger variations in the road normal break
up the highlight. Its strength follows the wet light setting, lamp colour, shadow
visibility and distance. Both the screen and hardware ray paths use the same
local light pass. No additional rays, light lists or frame history are required.

With drainage on, saturation progressively fills the asphalt grain between
pools. The wet sheen control and the filtered specular texture set the film
coverage. It darkens the diffuse surface and reflects more sky at grazing
angles. A zero reflection mask stays zero. As night falls, deeper pools
concentrate the lamp highlight around the reflected view direction. Its
width follows the apparent size of the light and residual surface roughness.
Ripples shift the highlight with the reflected scene. A softer streak remains
at the margins. No extra light appears without a visible local source.
Dry shading is unchanged.

Enhanced skylight treats tree cards, hedges and shrubs as clusters of leaves. Some skylight
reaches gaps in the canopy and some direct light passes through backlit
leaves. Clouds and shadow visibility still attenuate the direct term. Leaves in
the shade of their own plant keep up to 60% of that passed-on light; the shade of
anything else takes it all. The
world skylight slider controls this response. The extra fill and transmission
fade to a quarter strength at full night. Nearby lamps and headlamps still
illuminate leaves independently. With car skylight enabled,
upward-facing painted panels retain more of their indirect colour at night.
Unlit surfaces, lamps and glass keep their previous night response.

## City fixtures and traffic signals

These are native enhancements. ARCHIE's [Sun Set](https://nfsmods.xyz/mod/6659)
inspired the distinction between illuminated signs and light cast by nearby
fixtures. Only the installed scenery supplies geometry and textures. The
profiles and strengths here are independent artistic choices.

Only a physical signal head may show a controlled lens. Aligned companion
heads on one crossbar can share the approach state. A matched support can
identify the assembly, but never emits a traffic color itself. Hide the
glow on the rear of a housing. The overhead road light remains independent
of the signal state. Traffic stopping behavior stays on its own switch.

At night the local street lighting controls also cover pedestrian banner
lanterns, clustered boxes and globe lights. Keep their support metal dark.
Share one light per cluster, with a tighter range than a road lamp. Use
the same distance, damage and budget checks as other street fixtures.
Limit decorative lighting to recognized surfaces and use short pools for
covered entrances, shelters and industrial fixtures. Validate the same
views with lights off, in daylight, in rain and without replacement mods.

## Roadside warning lights and player beams

These are artistic enhancements to the local lighting options. Recognize
warning glass, lane symbols and freeway sign projectors by installed model
and material. Use the existing scenery animation or marker phase for both
the visible source and nearby spill. Keep the warning color on the beacon
above a group of crash barrels. Leave unmarked barrels dark. Aim sign
lights from the lower rail toward the front of the panel. Keep shadows
available for the player, with short, unshadowed pools for these fixtures.

Preserve the per-car optics, beam switch, damage and vehicle pitch.
Give the player adjustable extra throw and a gentler upper transition.
Keep traffic at the old shared brightness when reading a saved profile
without a separate traffic setting. The two controls then work independently.
Check the Viper on a dark straight, the sign gantry and a curve in rain.
