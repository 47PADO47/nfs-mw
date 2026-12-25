// Rain breaking up on a car's body. `uv` runs from -1 to 1 with +y away from the panel,
// `age` is the share of the life that has passed, `colour` is the light on the water.
const BODY_RAIN_SEED: f32 = 1000.0;
// From here on it is a drop on its way down: a streak along v, for as long as a shutter is open.
const FALLING_RAIN_SEED: f32 = 2000.0;

fn body_rain(uv: vec2<f32>, age: f32, seed: f32, colour: vec4<f32>) -> vec4<f32> {
    if seed >= FALLING_RAIN_SEED {
        let across = max(0.0, 1.0 - uv.x * uv.x);
        return vec4<f32>(colour.rgb, colour.a * across * across * (1.0 - smoothstep(0.3, 1.0, abs(uv.y))));
    }
    let pixel = max(fwidth(uv.x), fwidth(uv.y));
    // A crown: a bright foot where the drop broke and a handful of droplets on their own arcs.
    let s = fract((seed - BODY_RAIN_SEED) * 0.6180339);
    var cover = 0.0;
    for (var i = 0; i < 6; i++) {
        let r = vec2<f32>(wake_hash(vec2<f32>(f32(i) * 3.7 + 1.0, s * 91.0)), wake_hash(vec2<f32>(s * 57.0, f32(i) * 5.3 + 2.0)));
        let reach = (f32(i) - 2.5) / 2.5 * (0.5 + 0.4 * r.x);
        let at = vec2<f32>(reach * sqrt(age), -0.86 + (1.1 + 2.4 * r.y) * age - (0.7 + 1.5 * r.y) * age * age);
        // Droplets are stretched along their flight and never thinner than a pixel.
        let d = (uv - at) / vec2<f32>(1.0, 3.0 - 1.6 * age);
        let radius = 0.045 + 0.075 * r.x * r.y;
        let shown = max(radius, pixel);
        cover += (1.0 - smoothstep(shown * 0.45, shown, length(d))) * (radius * radius) / (shown * shown);
    }
    let foot = (uv - vec2<f32>(0.0, -0.86)) / vec2<f32>(0.30 + 0.6 * age, 0.12);
    cover += exp(-dot(foot, foot)) * (1.0 - age);
    return vec4<f32>(colour.rgb, colour.a * min(cover, 1.0) * (1.0 - age * age));
}
