# Garage paint and vinyl finishes

To enable extra finishes with Custom Glossy, add the following table to a content mod's
`mod.toml`, enable the mod and restart the game.

```toml
[garage]
finish_lab = true
```

Keep original part hashes, unlocks, swatch ordering, stock paint and the installed Custom page intact.
Expose the installed gloss colors under Matte, Satin, Pearl and Chrome. Use a compatible native finish as
the purchase and save fallback, retaining RGB and finish in the versioned garage extension. Never synthesize
a part identifier. Store an optional independent vinyl finish there, with absent fields retaining existing behavior.

Show the vinyl finish in the bottom-right family selector shared with spoilers, keeping the design name alone
under the carousel. Support trigger presses and clicks on both arrows in the shop and backroom. Restore the
selector on return from Showcase. The color screen keeps native channel navigation.
Stock vinyl clears the override. Changes use the regular preview, cancel, cart and purchase paths.
The opaque composite carries film coverage independently of RGB. Use a separate roughness, coat and pigment
response over covered pixels, leaving bare paint and accessories unaffected. Modulate metallic highlights
with a filtered, panel-anchored distribution of slopes, independent of the neutral outer coat. Fade unresolved
glints to the original average. Leave original shaders and unmodified profiles available.
