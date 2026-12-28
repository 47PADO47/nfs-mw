// The light of a surface that shows `shaded` without its sun and lamps and `shown` with a `share` of it lit by them.
// The art keeps sunlit surfaces much darker, next to their shade, than real sun does: `night.w` makes up for that.
fn bright_side(shaded: vec3<f32>, shown: vec3<f32>, share: f32) -> vec3<f32> {
    let without = to_light(shaded);
    return without + (to_light(shown) - without) * (share * bounce.night.w);
}
const SUNLIT_GROUND = 0.3;
// The light of open surroundings, which the authored ambient colour stands for: sky above, sunlit ground below.
fn surroundings(height: f32) -> vec3<f32> {
    if height >= 0.0 { return to_light(bounce.ambient.rgb * bounce.night.rgb); }
    // Ground of middling colour, mostly in shade: shade next to sunlit ground gains light.
    let sun = bounce.direct.rgb * max(bounce.sun.z, 0.0);
    let shaded = 0.5 * bounce.ambient.rgb * bounce.night.rgb;
    return bright_side(shaded, shaded + 0.5 * sun * bounce.night.rgb, SUNLIT_GROUND);
}
// What an ordinary surface with this `normal` gets of it: the authored ambient colour suits a place where some of the
// surroundings are hidden, so only a quarter less light than fully open ground counts as neutral.
const ORDINARY = 0.75;
fn open_light(normal: vec3<f32>) -> vec3<f32> {
    return ORDINARY * mix(surroundings(-1.0), surroundings(1.0), clamp(normal.z * 0.5 + 0.5, 0.0, 1.0));
}
