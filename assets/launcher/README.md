# Launcher background

`background.jpg` is the picture behind the launcher's pages: an empty road under an overpass at dusk, 1920 by 1080 pixels.

Provenance: generated for this project with OpenAI's image generation tool on 2026-12-24, from the text below only; no picture was
given as input. It shows no real brand, car, person or text, and holds nothing from the game. Afterwards it was scaled, lightened a
little and given a fine grain. It is embedded in the launcher (`crates/nfsmw-launcher/src/ui/art.rs`), and its fingerprint is pinned in
`xtask/src/leak.rs` (`REVIEWED_MEDIA`): replacing the file means reviewing the new picture's source and updating that fingerprint.

The text it was made from:

> Original cinematic photograph, maximum quality and largest native resolution, 3840x2160 landscape 16:9 full bleed. Mid-2000s
> American industrial city street racing atmosphere at the very end of dusk after rain. Very dim, calm, deliberately underexposed
> background for superimposed white and amber type. Render only the photograph. The entire left 45 percent from top to bottom is
> nearly featureless smooth blue-black shadow, no bright points or edges, naturally blending into the scene. The upper sky is also
> deep charcoal. Most tones #080A0E through #1A222C. One small muted tobacco amber glow in distant haze low on the right horizon,
> heavily dimmed, no visible sun, no hot highlights. Wet asphalt has a soft diffuse sheen. Minimal detail, quiet darkness, subtle
> natural photographic texture. No people, text, letters, numbers, logos, badges, licence plates, signs, watermarks, light trails,
> neon, lit windows or visible light sources. No existing game imagery. A very low camera looks down a wide completely empty
> unmarked road curving under a sweeping concrete freeway overpass coming in from the upper right. Its piers frame a faint layered
> downtown silhouette in the mist at 75 percent across, 65 percent down. Deep shadow under the bridge flows into the left
> foreground. No vehicles whatsoever.
