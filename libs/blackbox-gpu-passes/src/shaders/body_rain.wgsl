// Rain breaking up on a car's body. `uv` runs from -1 to 1 with +y away from the panel,
// `age` is the share of the life that has passed, `colour` is the light on the water.
const BODY_RAIN_SEED: f32 = 1000.0;
// From here on it is a drop on its way down: a streak along v, for as long as a shutter is open.
const FALLING_RAIN_SEED: f32 = 2000.0;
// And from here on a sheet of distant rain. `age` is how far it has fallen, in rows of its pattern.
const RAIN_SHEET_SEED: f32 = 3000.0;
const RAIN_SHEET_ROWS: f32 = 5.0;
const RAIN_SHEET_PERIOD: f32 = 64.0;

fn rain_sheet_hash(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2<f32>(0.1031, 0.0973));
    let t = q + dot(q, q.yx + vec2<f32>(19.19));
    return fract((t.x + t.y) * t.x * 13.7);
}

// Columns of drops, each with its own pace of long and short lines, in a soft-edged patch.
fn rain_sheet(uv: vec2<f32>, fallen: f32, own_seed: f32) -> f32 {
    let seed = floor(own_seed);
    // How far motion has run the lines together, in the rest of the number.
    let blur = clamp((own_seed - seed - 0.25) * 2.0, 0.0, 1.0);
    let edge = max(vec2<f32>(0.0), vec2<f32>(1.0) - uv * uv);
    let patch_cover = edge.x * edge.x * edge.y * edge.y;
    let across = uv.x * 70.0;
    let column = floor(across);
    let own = rain_sheet_hash(vec2<f32>(column + 71.0, seed * 7.0 + 3.0));
    let along = uv.y * RAIN_SHEET_ROWS + own * 9.0 + fallen + RAIN_SHEET_PERIOD;
    let row = floor(along) - RAIN_SHEET_PERIOD * floor(along / RAIN_SHEET_PERIOD);
    let line = rain_sheet_hash(vec2<f32>(column * 1.7 + 211.0, row * 3.1 + seed));
    let within = fract(along);
    let from_middle = fract(across) * 2.0 - 1.0;
    let thin = 1.0 - from_middle * from_middle;
    let drops = line * line * line * smoothstep(0.0, 0.25, within) * smoothstep(0.0, 0.45, 1.0 - within) * thin * 1.7;
    // Lines finer than the picture turn into their average.
    let fine = max(blur, smoothstep(0.35, 1.1, fwidth(across)));
    return patch_cover * (0.05 + 0.38 * mix(drops, 0.17, fine));
}

// How much of the falling rain shows against the bare sky. A bright one hides it.
fn rain_before_sky(age: f32, seed: f32) -> f32 {
    return select(1.0, 0.45, seed >= RAIN_SHEET_SEED || (seed >= FALLING_RAIN_SEED && age < 1.0));
}

fn body_rain(uv: vec2<f32>, age: f32, seed: f32, colour: vec4<f32>) -> vec4<f32> {
    if seed >= RAIN_SHEET_SEED {
        return vec4<f32>(colour.rgb, colour.a * rain_sheet(uv, age, seed - RAIN_SHEET_SEED));
    }
    if seed >= FALLING_RAIN_SEED {
        let across = max(0.0, 1.0 - uv.x * uv.x);
        // A drop trembles as it falls: it glints here and there along its path instead of drawing an even line.
        let glint = 0.72 + 0.28 * sin(uv.y * (3.0 + 4.0 * fract(age)) + fract(age) * 41.0);
        return vec4<f32>(colour.rgb, colour.a * across * across * glint * (1.0 - smoothstep(0.2, 1.0, abs(uv.y))));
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
