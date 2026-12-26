# Adaptive exposure

Enable **Auto exposure** in the native F8 Look tab or run `set auto_exposure on`. Use `off` for the authored image. Selecting either visual style resets the saved toggle to off.

A fixed 64 × 64 grid samples the internal HDR image before grading or bloom. The compute shader bins log₂ luminance in quarter-stop steps, discards the darkest and brightest 10%, and averages the remainder. Headlights and small tunnel exits therefore have limited influence.

The meter uses the scene's display-encoded values. Its neutral band is −3.1 to −1.8 in mean log₂ luminance. Current example views put a lit night street around −2.9, a lit tunnel around −2.3 and a partially shaded daytime road around −1.9. The old lower edge of −1.45 sent most of these views straight to maximum lift. Subject, camera angle, lighting and weather matter, so these examples are not fixed values for every tunnel or street.

Outside the band, the target moves toward the nearest edge. A dark road can gain up to 0.45 stops. Open sky or a bright road can lose up to 0.125 stops. The exponential response takes about 0.63 seconds to brighten halfway toward a new target and 0.23 seconds to darken halfway. Cuts and the first frame snap to the target. These are artistic settings.

The fullscreen draw applies the correction after temporal reconstruction and before Visual Treatment, bloom and tone mapping. Positive correction fades to zero as the strongest channel approaches 0.85. All channels get the same multiplier, so a coloured sign keeps its hue and existing HDR highlights keep their energy. Negative correction still affects the whole image.

The draw subtracts any brightness boost that Visual Treatment will supply from the available lift, down to zero. The pulse itself never reaches the meter. Lightning lights the scene directly, so the meter holds its history during a strike and the lightning level reduces the lift as the strike brightens. A cut during lightning uses neutral exposure until the first clear sample. Frame generation receives the finished scene. Mirror views skip the meter and HUD drawing follows the chain.

Metering uses 4,096 reads per rendered frame. At 3840 × 2160 a separate RGBA16F fullscreen read and write represents about 133 MB of nominal image traffic before compression and caching. The pass requires native compute support.

The histogram and percentile reduction adapt Bevy 0.20's auto-exposure approach to one WGSL workgroup. See [Bevy's source](https://github.com/bevyengine/bevy/tree/v0.20.0/crates/bevy_post_process/src/auto_exposure) and [Bruno Opsenica's luminance histogram explanation](https://bruop.github.io/exposure/).
