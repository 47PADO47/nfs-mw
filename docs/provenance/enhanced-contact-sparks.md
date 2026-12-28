# Enhanced wall contact effects

Original implementation using the existing collision callbacks, surface identifiers and renderer
primitives. The wall spray is procedural. Object and ground selection read installed effect records.

- [Codemasters interview on DiRT Showdown](https://www.fxguide.com/fxfeatured/happy-accidents-in-dirt-showdown/)
  describes localized emitters responding to force and contact material.
- [Track photography from Brands Hatch](https://brandshatch.msv.com/BH-21-BGTF3) provided a visual reference
  for the scale of hot fragments trailing a moving car.

The rates, colour curves, contact filtering and drag are original design choices. This style does
not attempt to reconstruct a specific game's effects.

The fine spray takes visual cues from the low fan and scattered rebounds at
[the bridge landing](https://www.youtube.com/watch?v=Vf50UQl2IJs&t=298s) and from short, pale
streaks during roadside impacts in player-supplied racing footage. These references informed
the distribution of motion and colour. All geometry is generated from live contacts.

The shared response uses the existing paired contact callbacks, simulation surface hierarchy
and native local lights. The visual distinction between object hits and scrapes was reviewed
in player-supplied night footage. The glints approximate reflection with an angular response.
Pulse duration, intensity, fragmentation thresholds and variation with distance are authored here.

## Material gates and scripted effects

The [source contact specification](../specs/source-contact-effects.md) and its PC
provenance describe selection independently for each body. Installed PC group inspection
and the booth detachment fixture distinguish collision callbacks from the separate object
sequence. The latter can request two glass groups with a spark layer and a separate dust
group. The animated spark texture uses the hash of the full ANIM suffix even though
the stored label ends in ANI. The visual treatment and F8 percentages are project choices.

An installed comparison of the two readers found that the PC contact reader discarded
the metal-on-concrete effect solely because its wrapper omitted motion inheritance.
The zero fallback is shared with the object effect reader. This also applies to the
Original PC contact path. The glass sparkle changes opacity twice during its short life.
At 60 Hz the first dark sample could retire it before its second glint. Enhanced mode
keeps only that glint emitter alive through the dark interval.
