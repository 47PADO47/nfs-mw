// Turning one noisy ray per half-resolution pixel into smooth light: history, then widening blurs that stay on the
// surface, then a surface-aware step up to full resolution.
@group(0) @binding(1) var light: texture_2d<f32>;
// View depth, octahedral normal, surface class (0 empty, 1 solid, 2 tree card).
@group(0) @binding(2) var surface: texture_2d<f32>;
@group(0) @binding(3) var history_light: texture_2d<f32>;
@group(0) @binding(4) var history_surface: texture_2d<f32>;
@group(0) @binding(5) var motion: texture_2d<f32>;
@group(0) @binding(6) var depth: texture_depth_2d;
@group(0) @binding(7) var normals: texture_2d<f32>;
@group(0) @binding(8) var out_light: texture_storage_2d<rgba16float, write>;

// Frames a pixel averages at most.
const MEMORY = 32.0;
// Leaf cards in one crown intersect at arbitrary angles. A plane test isolates individual
// fragments and gives a single ray the whole weight. Share only indirect light between cards
// at similar depths, tapering to zero at a quarter of the view depth or four metres.
fn crown_weight(depth_here: f32, depth_there: f32) -> f32 {
    let reach = min(4.0, depth_here * 0.25);
    return 1.0 - smoothstep(0.0, reach, abs(depth_here - depth_there));
}

// Cells between the taps of a blur.
override SPACING: i32 = 1;

// Alpha counts the frames in the average.
@compute @workgroup_size(8, 8)
fn accumulate(@builtin(global_invocation_id) id: vec3<u32>) {
    let cell = vec2<i32>(id.xy);
    let size = vec2<i32>(bounce.size.zw);
    if any(cell >= size) { return; }
    let now = textureLoad(light, cell, 0);
    let here = textureLoad(surface, cell, 0);
    let pixel = cell_pixel(cell);
    let moved = textureLoad(motion, pixel, 0);
    if here.w < 0.5 || bounce.view.w < 0.5 || moved.w < 0.5 || moved.z <= 0.0 {
        textureStore(out_light, cell, now);
        return;
    }
    let uv = pixel_uv(pixel) + moved.xy * vec2<f32>(0.5, -0.5) + bounce.sampling.xy;
    let expected = at_depth(bounce.previous_to_world, uv, bounce.view.y / moved.z);
    let normal = decode_normal(here.yz);
    let tolerance = max(0.03, moved.z * bounce.view.z * 3.0);
    let location = (uv * bounce.size.xy - 1.5) * 0.5;
    let base = vec2<i32>(floor(location));
    let f = fract(location);
    var sum = vec4<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 4; i++) {
        let corner = vec2<i32>(i & 1, i >> 1u);
        let q = base + corner;
        if any(q < vec2<i32>(0)) || any(q >= size) { continue; }
        let old = textureLoad(history_surface, q, 0);
        if old.w != here.w || dot(normal, decode_normal(old.yz)) < 0.85 { continue; }
        let point = at_depth(bounce.previous_to_world, pixel_uv(cell_pixel(q)), bounce.view.y / old.x);
        if abs(dot(point - expected, normal)) > tolerance { continue; }
        let share = select(1.0 - f, f, corner != vec2<i32>(0));
        sum += textureLoad(history_light, q, 0) * (share.x * share.y);
        total += share.x * share.y;
    }
    if total < 0.01 {
        textureStore(out_light, cell, now);
        return;
    }
    let old = sum / total;
    let count = min(old.a + 1.0, MEMORY);
    textureStore(out_light, cell, vec4<f32>(mix(old.rgb, now.rgb, 1.0 / count), count));
}

// How far two surface points may be off each other's plane, as a weight.
fn beside(point: vec3<f32>, world: vec3<f32>, normal: vec3<f32>, tolerance: f32) -> f32 {
    let off = dot(point - world, normal) / tolerance;
    return exp(-off * off);
}
fn cell_point(cell: vec2<i32>, view_depth: f32) -> vec3<f32> {
    return at_depth(bounce.clip_to_world, pixel_uv(cell_pixel(cell)), bounce.view.x / view_depth);
}

@compute @workgroup_size(8, 8)
fn blur(@builtin(global_invocation_id) id: vec3<u32>) {
    let cell = vec2<i32>(id.xy);
    let size = vec2<i32>(bounce.size.zw);
    if any(cell >= size) { return; }
    let centre = textureLoad(light, cell, 0);
    let here = textureLoad(surface, cell, 0);
    if here.w < 0.5 {
        textureStore(out_light, cell, centre);
        return;
    }
    let world = cell_point(cell, here.x);
    let normal = decode_normal(here.yz);
    let tolerance = max(0.02, here.x * bounce.view.z * 2.0 * f32(SPACING));
    // Averages with few frames count for less, so newly shown surfaces borrow from their settled neighbours.
    var total = 0.25 * max(centre.a, 1.0);
    var sum = centre.rgb * total;
    for (var i = 0; i < 9; i++) {
        let step = vec2<i32>(i % 3, i / 3) - 1;
        let q = cell + step * SPACING;
        if all(step == vec2<i32>(0)) || any(q < vec2<i32>(0)) || any(q >= size) { continue; }
        let there = textureLoad(surface, q, 0);
        if there.w != here.w { continue; }
        let facing = max(dot(normal, decode_normal(there.yz)), 0.0);
        let value = textureLoad(light, q, 0);
        let kernel = select(0.125, 0.0625, step.x != 0 && step.y != 0);
        let plane = pow(facing, 24.0) * beside(cell_point(q, there.x), world, normal, tolerance);
        let support = select(plane, crown_weight(here.x, there.x), here.w == 2.0);
        let weight = kernel * max(value.a, 1.0) * support;
        sum += value.rgb * weight;
        total += weight;
    }
    textureStore(out_light, cell, vec4<f32>(sum / total, centre.a));
}

// The result: what the authored ambient light of each pixel is multiplied with.
@compute @workgroup_size(8, 8)
fn resolve(@builtin(global_invocation_id) id: vec3<u32>) {
    let pixel = vec2<i32>(id.xy);
    if any(pixel >= vec2<i32>(bounce.size.xy)) { return; }
    let d = textureLoad(depth, pixel, 0);
    let encoded = textureLoad(normals, pixel, 0);
    if d <= 0.0 || encoded.a == 0.0 {
        textureStore(out_light, pixel, vec4<f32>(1.0));
        return;
    }
    let world = at_depth(bounce.clip_to_world, pixel_uv(pixel), d);
    let normal = normalize(encoded.xyz * 2.0 - 1.0);
    let tolerance = max(0.03, bounce.view.x / d * bounce.view.z * 4.0);
    let location = (vec2<f32>(pixel) - 1.0) * 0.5;
    let base = vec2<i32>(floor(location));
    let f = fract(location);
    var sum = vec3<f32>(0.0);
    var total = 0.0;
    for (var i = 0; i < 4; i++) {
        let corner = vec2<i32>(i & 1, i >> 1u);
        let q = clamp(base + corner, vec2<i32>(0), vec2<i32>(bounce.size.zw) - 1);
        let there = textureLoad(surface, q, 0);
        if there.w != abs(encoded.a) { continue; }
        let share = select(1.0 - f, f, corner != vec2<i32>(0)) + 0.02;
        let facing = max(dot(normal, decode_normal(there.yz)), 0.0);
        let plane = pow(facing, 8.0) * beside(cell_point(q, there.x), world, normal, tolerance) + 1e-4;
        let support = select(plane, crown_weight(bounce.view.x / d, there.x), there.w == 2.0);
        let weight = share.x * share.y * support;
        sum += textureLoad(light, q, 0).rgb * weight;
        total += weight;
    }
    if total <= 0.0 {
        textureStore(out_light, pixel, vec4<f32>(1.0));
        return;
    }
    // This much light stays in both: a moonlit night hardly changes and its noise does not turn into large ratios.
    let floor_light = to_light(vec3<f32>(0.14));
    let ratio = to_display((sum / total + floor_light) / (open_light(normal) + floor_light));
    let bounded = clamp(ratio, vec3<f32>(bounce.direct.w), vec3<f32>(6.0));
    // Alpha above 1 marks light from paths, and 2 that their rays already sampled the directional rendered sky so
    // materials skip the unoccluded spherical-harmonic skylight (`shadow_receiver.wgsl`).
    let tag = select(select(1.0, 1.25, bounce.path.x > 1u), 2.0, bounce.sky_flags.w > 0.5);
    textureStore(out_light, pixel, vec4<f32>(mix(vec3<f32>(1.0), bounded, bounce.ambient.w), tag));
}
