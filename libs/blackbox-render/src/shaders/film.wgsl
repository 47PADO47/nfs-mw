// The film camera (`FilmEffects`): the bend of the lens, colour fringes at its edge and grain, in one pass on the
// upscaled picture, before the display mapping and the UI. The colours are display encoded; HDR goes above 1.
// params.a: bend, fringe (share of the distance to a corner), grain (deviation), grain size in pixels.
// params.b: grain seed, 1 when the picture it reads has the size it writes, then unused.

fn wide(uv: vec2<f32>) -> vec4<f32> {
    return textureSampleLevel(src, samp, uv, 0.0);
}

// Catmull-Rom from five bilinear reads (the corners are left out), held within what it read: a bent picture stays
// sharp and bright lamps get no dark ring.
fn sharp(uv: vec2<f32>, size: vec2<f32>) -> vec4<f32> {
    let at = uv * size;
    let centre = floor(at - 0.5) + 0.5;
    let f = at - centre;
    let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
    let w1 = 1.0 + f * f * (-2.5 + 1.5 * f);
    let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
    let w3 = f * f * (-0.5 + 0.5 * f);
    let w12 = w1 + w2;
    let p0 = (centre - 1.0) / size;
    let p12 = (centre + w2 / w12) / size;
    let p3 = (centre + 2.0) / size;
    let mid = wide(p12);
    let up = wide(vec2<f32>(p12.x, p0.y));
    let left = wide(vec2<f32>(p0.x, p12.y));
    let right = wide(vec2<f32>(p3.x, p12.y));
    let down = wide(vec2<f32>(p12.x, p3.y));
    let wm = w12.x * w12.y;
    let wu = w12.x * w0.y;
    let wl = w0.x * w12.y;
    let wr = w3.x * w12.y;
    let wd = w12.x * w3.y;
    let sum = (mid * wm + up * wu + left * wl + right * wr + down * wd) / (wm + wu + wl + wr + wd);
    let low = min(mid, min(min(up, down), min(left, right)));
    let high = max(mid, max(max(up, down), max(left, right)));
    return clamp(sum, low, high);
}

// Three random numbers from three integers: the PCG hash of Jarzynski and Olano, "Hash Functions for GPU Rendering".
fn random(cell: vec2<i32>, seed: u32) -> vec3<f32> {
    var v = vec3<u32>(bitcast<vec2<u32>>(cell), seed) * 1664525u + 1013904223u;
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    v = v ^ (v >> vec3<u32>(16u));
    v.x += v.y * v.z;
    v.y += v.z * v.x;
    v.z += v.x * v.y;
    return vec3<f32>(v >> vec3<u32>(8u)) / 16777216.0 * 2.0 - 1.0;
}

fn clumps(at: vec2<f32>, seed: u32) -> vec3<f32> {
    let cell = vec2<i32>(floor(at));
    let f = smoothstep(vec2<f32>(0.0), vec2<f32>(1.0), fract(at));
    let top = mix(random(cell, seed), random(cell + vec2<i32>(1, 0), seed), f.x);
    let bottom = mix(random(cell + vec2<i32>(0, 1), seed), random(cell + vec2<i32>(1, 1), seed), f.x);
    return mix(top, bottom, f.y);
}

// Two layers turned against each other, so no grid shows; the deviation is about 1.
fn grain(pixel: vec2<f32>, seed: u32) -> vec3<f32> {
    let at = pixel / params.a.w;
    let fine = clumps(vec2<f32>(0.8 * at.x - 0.6 * at.y, 0.6 * at.x + 0.8 * at.y), seed);
    let coarse = clumps(vec2<f32>(0.471 * at.x + 0.335 * at.y, 0.471 * at.y - 0.335 * at.x), seed ^ 0x9e3779b9u);
    let noise = (fine + 0.6 * coarse) * 2.2;
    // Mostly brightness, a little colour.
    return mix(vec3<f32>(noise.x), noise, 0.22);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let size = vec2<f32>(textureDimensions(src));
    let half = size * 0.5;
    let p = (in.uv - 0.5) * size;
    let r2 = dot(p, p) / dot(half, half);
    let bend = params.a.x;
    let uv = p * ((1.0 + bend * r2) / (1.0 + bend)) / size + 0.5;
    var colour: vec4<f32>;
    if bend == 0.0 && params.b.y == 1.0 {
        colour = textureLoad(src, vec2<i32>(in.clip.xy), 0);
    } else {
        colour = sharp(uv, size);
    }
    // None in the middle half of the picture, and only where it is more than a trace.
    let drift = params.a.y * smoothstep(0.12, 1.0, r2);
    if drift * length(p) > 0.05 {
        let away = (uv - 0.5) * drift;
        colour.r = sharp(uv + away, size).r;
        colour.b = sharp(uv - away, size).b;
    }
    if params.a.z > 0.0 {
        let light = max(dot(colour.rgb, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
        // Black stays black, the darker middle tones carry the grain, and a bright flat sky gets less than half of it;
        // lamps in HDR get less again.
        let amount = smoothstep(0.0, 0.3, light) * mix(1.0, 0.4, smoothstep(0.25, 0.7, light)) / (1.0 + 3.0 * max(light - 1.0, 0.0));
        let noise = grain(in.clip.xy, u32(params.b.x)) * params.a.z * amount;
        colour = vec4<f32>(max(colour.rgb + noise, min(colour.rgb, vec3<f32>(0.0))), colour.a);
    }
    return colour;
}
