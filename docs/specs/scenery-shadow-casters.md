# Scenery sun-caster categories

The colour and shadow feeds have independent eligibility. Background panorama
models (`PAN_`, `PANORAMA` and `STADIUMLOD`, case insensitive), sky art and authored shadow overlays are not
physical sun occluders. Keep their normal colour/reflection placement intact.
Ordinary terrain, buildings, trees and props remain eligible; texture alpha and
renderer material rules decide which triangles contribute.

A backdrop section (number 90 to 99 within its letter) casts only while it is drawn, whatever its models are called.
It is a stand-in for a distant part of the map with its own coarse ground, and in the zones that do not draw it that
ground lies above the real roads. Extra sections loaded for shadows alone are never backdrops. Every other section
holds real scenery: a far section (`n + 40`) is always drawn together with its near one, so all of them keep casting
outside the camera view.

Scenery the selected world detail leaves out of the colour view casts nothing
either: some places hold two versions of the same objects, one for low and one for
full detail, and only the drawn one may shade the ground.

This is a remake content policy, not a recovered original-game flag decoder.
Installed panorama geometry can span and overlap playable roads; treating every
opaque range as an occluder creates broad false shadows after off-PVS streaming.
The city skylines (`Panorama_City`, `Panorama_TC_*`) reach over 500 m high; through the
[sun shafts](../sun-shafts.md) their false shadows show as hard bright and dark bands in an empty sky.
Do not infer the category from world position or size. Classification belongs in
the game scene, not in the generic rendering library.

Original and Enhanced styles share authored world material families. Simple
world shading remains an internal fallback for unsupported effects/backends.
Old profiles migrate to this baseline; quality changes preserve it. Custom sun
maps, contact detail, ambient occlusion and optional car shading stay independent.

Validate that installed panorama models still have colour meshes but never enter
the sun feed, and ordinary terrain/buildings/foliage retain their eligibility.
