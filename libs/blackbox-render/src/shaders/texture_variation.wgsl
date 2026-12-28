// Texture variation (F8), shared by `scene.wgsl` and `normal.wgsl`; docs/specs/texture-variation.md. `code` is
// `TextureVariation::code`: the cell, then in eighths the axis (0 longer side, 1 both, 2 u, 3 v), the tone (*4: 1 built,
// 2 ground), stains only (*16) and the steps (*32).

// Two offsets of the texture and how far the pixel is from the first to the second (before the colour is known).
struct TileShift { a: vec2<f32>, b: vec2<f32>, blend: f32, soft: f32 };

fn tile_cell(code: f32) -> f32 { return code - 8.0 * floor(code / 8.0); }
fn tile_bits(code: f32) -> u32 { return u32(code / 8.0); }
fn tile_axis(code: f32) -> u32 { return tile_bits(code) & 3u; }
fn tile_stains(code: f32) -> bool { return (tile_bits(code) & 16u) != 0u && tile_cell(code) > 0.0; }
fn tile_shifts(code: f32) -> bool { return (tile_bits(code) & 16u) == 0u && tile_cell(code) > 0.0; }

fn tile_hash(p: vec3<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 1597334677u ^ bitcast<u32>(p.y) * 3812015801u ^ bitcast<u32>(p.z) * 2798796415u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    return f32((h ^ (h >> 13u)) & 65535u) / 65535.0;
}
// Value noise in [0, 1]. Three-dimensional, so walls vary along their height as ground does along the plane.
fn tile_noise(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let t = f * f * (vec3(3.0) - 2.0 * f);
    let low = mix(mix(tile_hash(i), tile_hash(i + vec3(1, 0, 0)), t.x),
        mix(tile_hash(i + vec3(0, 1, 0)), tile_hash(i + vec3(1, 1, 0)), t.x), t.y);
    let high = mix(mix(tile_hash(i + vec3(0, 0, 1)), tile_hash(i + vec3(1, 0, 1)), t.x),
        mix(tile_hash(i + vec3(0, 1, 1)), tile_hash(i + vec3(1, 1, 1)), t.x), t.y);
    return mix(low, high, t.z);
}

// The picture is read at one of eight offsets picked by a smooth noise, and blends into the next offset where the noise moves
// between them (after Quilez, "Texture repetition", technique 3).
fn tile_shift(uv: vec2<f32>, size: vec2<f32>, world: vec3<f32>, code: f32) -> TileShift {
    if tile_axis(code) >= 2u { return tile_slide(world, code); }
    // A strip (one side longer) repeats only along its length, across it runs an authored edge: shifts stay on the long
    // axis unless the texture is known to tile both ways.
    let both = size.x == size.y || tile_axis(code) == 1u;
    let axes = select(select(vec2(1.0, 0.0), vec2(0.0, 1.0), size.y > size.x), vec2(1.0), both);
    let k = tile_noise(vec3(uv / max(tile_cell(code), 0.25), 0.5)) * 8.0;
    let i = floor(k);
    return TileShift(sin(vec2(3.0, 7.0) * i) * axes, sin(vec2(3.0, 7.0) * (i + 1.0)) * axes, k - i, 0.3);
}
// A wall slides along one axis only, so courses, copings and drip lines stay level. The noise is in world metres: copies of
// one model share their UVs and still differ. With steps the offset is a whole number of panels, and the joints stay put.
// Four offsets over the noise's range: with more, the changes come so close together that they show as bands on plain
// concrete. The finer noise roughens the line of a change, which would otherwise be a smooth arc.
fn tile_slide(world: vec3<f32>, code: f32) -> TileShift {
    let k = tile_noise(world / max(tile_cell(code), 0.25) + vec3(0.31, 0.57, 0.13)) * 4.0 + 0.4 * (tile_noise(world * 5.0) - 0.5);
    let i = floor(k);
    // Multiples of the golden ratio: neighbouring offsets are always far apart.
    var along = fract(vec2(i, i + 1.0) * 0.618034);
    let steps = f32(tile_bits(code) >> 5u);
    if steps > 0.0 { along = floor(along * steps) / steps; }
    let axis = select(vec2(1.0, 0.0), vec2(0.0, 1.0), tile_axis(code) == 3u);
    return TileShift(along.x * axis, along.y * axis, k - i, 0.28);
}
// The share of the second read: the difference between the two decides where exactly the seam runs.
fn tile_blend(shift: TileShift, a: vec3<f32>, b: vec3<f32>) -> f32 {
    return smoothstep(0.5 - shift.soft, 0.5 + shift.soft, shift.blend - 0.1 * dot(a - b, vec3(1.0)));
}
// A picture of one panel cannot slide: its joints and details stay, and its large stains (what an eighth of the picture
// shows) come from elsewhere along the wall. The factor on the display-encoded colour.
fn tile_stain(map: texture_2d<f32>, map_sampler: sampler, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, world: vec3<f32>, code: f32) -> f32 {
    let size = vec2<f32>(textureDimensions(map));
    // Never finer than what the pixel covers: from afar the two reads meet and the factor goes to 1.
    let covered = 0.5 * log2(max(max(dot(gx * size, gx * size), dot(gy * size, gy * size)), 1.0));
    let level = max(log2(max(min(size.x, size.y), 8.0) / 8.0), covered);
    let shift = tile_slide(world, code);
    let luma = vec3(0.3, 0.6, 0.1);
    let own = dot(textureSampleLevel(map, map_sampler, uv, level).rgb, luma);
    let first = dot(textureSampleLevel(map, map_sampler, uv + shift.a, level).rgb, luma);
    let second = dot(textureSampleLevel(map, map_sampler, uv + shift.b, level).rgb, luma);
    let other = mix(first, second, smoothstep(0.0, 1.0, shift.blend));
    return clamp((other + 0.025) / (own + 0.025), 0.78, 1.28);
}

// An octave of `size` metres about its mean, gone before a pixel covers a quarter of it.
fn tile_octave(world: vec3<f32>, size: f32, footprint: f32) -> f32 {
    return (tile_noise(world / size) - 0.5) * (1.0 - smoothstep(0.1 * size, 0.25 * size, footprint));
}
// The factor on the display-encoded colour. Zero-mean in linear light: patches of 50, 17 and 5 m, and a warmer or
// cooler hue over 35 m (drier grass, damper stone). `footprint` is the pixel's size in the world.
fn tile_tone(world: vec3<f32>, footprint: f32, code: f32) -> vec3<f32> {
    let kind = (tile_bits(code) >> 2u) & 3u;
    if kind == 0u { return vec3(1.0); }
    let strength = select(0.55, 1.0, kind > 1u);
    let tone = 0.45 * tile_octave(world, 50.0, footprint) + 0.40 * tile_octave(world + vec3(71.3), 17.0, footprint)
        + 0.25 * tile_octave(world + vec3(19.7), 5.0, footprint);
    let warm = tile_octave(world + vec3(133.1), 35.0, footprint) * select(0.10, 0.22, kind > 1u);
    let linear = (1.0 + strength * tone) * (vec3(1.0) + warm * vec3(1.0, 0.15, -1.0));
    return pow(max(linear, vec3(0.0)), vec3(1.0 / 2.2));
}
