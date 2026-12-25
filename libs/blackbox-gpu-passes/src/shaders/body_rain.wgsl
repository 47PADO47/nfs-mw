// Rain breaking up on a car's body. `uv` runs from -1 to 1 with +y away from the panel (splashes) or downwind (veils),
// `age` is the share of the life that has passed, `colour` is the light on the water.
const BODY_RAIN_SEED: f32 = 1000.0;
const BODY_VEIL_SEED: f32 = 2000.0;

// One size of flying drops: `grid` cells across and along, each with at most one dash at its own place.
fn veil_drops(uv: vec2<f32>, age: f32, seed: f32, grid: vec2<f32>) -> f32 {
    let column = floor(uv.x * grid.x);
    // Every column flies at its own pace.
    let pace = wake_hash(vec2<f32>(column + 7.0, seed));
    let p = vec2<f32>(uv.x * grid.x, uv.y * grid.y - age * (1.5 + 3.0 * pace) + pace * 11.0);
    let cell = floor(p);
    let r = vec2<f32>(wake_hash(cell + vec2<f32>(seed, 3.0)), wake_hash(cell + vec2<f32>(19.0, seed)));
    let at = p - cell - vec2<f32>(0.3 + 0.4 * r.x, 0.35 + 0.3 * r.y);
    let radius = 0.07 + 0.10 * r.y;
    // Never thinner than a pixel; a drop that is widened for that gets fainter.
    let shown = max(radius, fwidth(uv.x) * grid.x * 0.75);
    let d = length(at / vec2<f32>(shown, 0.16 + 0.18 * r.x));
    return (1.0 - smoothstep(0.3, 1.0, d)) * (radius / shown) * step(0.45, fract(r.x * 7.0 + r.y));
}

fn body_rain(uv: vec2<f32>, age: f32, seed: f32, colour: vec4<f32>) -> vec4<f32> {
    let pixel = max(fwidth(uv.x), fwidth(uv.y));
    if seed >= BODY_VEIL_SEED {
        // Torn water: short dashes of single drops along the wind, in a mist that is too fine to see drops in.
        let s = seed - BODY_VEIL_SEED;
        let edge = max(0.0, 1.0 - uv.x * uv.x) * smoothstep(-1.0, -0.45, uv.y) * (1.0 - smoothstep(-0.2, 1.0, uv.y));
        let mist = smoothstep(0.25, 0.95, wake_noise(vec2<f32>(uv.x * 1.7 + s, uv.y * 1.3 - 1.5 * age + s * 0.7)));
        let density = min(1.0, 0.34 * mist + veil_drops(uv, age, s, vec2<f32>(9.0, 3.0)) + 0.7 * veil_drops(uv, age, s + 41.0, vec2<f32>(17.0, 5.0)));
        return vec4<f32>(colour.rgb, colour.a * edge * density);
    }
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
