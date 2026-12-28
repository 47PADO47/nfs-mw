// Surface layers (F8): variation of repeating pictures in place, and decals projected on the world;
// docs/specs/surface-layers.md. Appended after `texture_variation.wgsl`. Nothing here moves a picture that has joints:
// its bricks take each other's colours, its blotches are evened out, and wear lies on top, anchored in the world.
// `layers` is `TextureVariation::layer_code`: minus (1 for decals, plus 2 times the variation map).
@group(LAYER_GROUP) @binding(LAYER_MAPS) var variation_maps: texture_2d_array<f32>;
@group(LAYER_GROUP) @binding(LAYER_PICTURES) var decal_pictures: texture_2d_array<f32>;
// 16384 slot headers (first texel, count, 16-bit cell mask), then four texels per decal of each cell (`gpu/surface_layers.rs`).
@group(LAYER_GROUP) @binding(LAYER_LIST) var decal_list: texture_2d<f32>;

const LAYER_MAP_SIZE = 512;
const DECAL_CELL = 8.0;
const DECAL_ROW = 1024;

fn layer_bits(layers: f32) -> u32 { return u32(max(-layers, 0.0) + 0.5); }
fn layers_vary() -> bool { return (u32(layer_switches()) & 1u) != 0u; }
fn layers_wear() -> f32 { return 4.0 * fract(layer_switches()); }
// A texture varies in place when it has a map or the game listed it for the older variation.
fn layer_varies(code: f32, layers: f32) -> bool { return layers_vary() && (code > 0.0 || layer_bits(layers) > 1u); }
fn takes_decals(layers: f32) -> bool { return (layer_bits(layers) & 1u) != 0u && (u32(layer_switches()) & 2u) != 0u; }

fn layer_hash(p: vec3<i32>) -> u32 {
    var h = bitcast<u32>(p.x) * 1597334677u ^ bitcast<u32>(p.y) * 3812015801u ^ bitcast<u32>(p.z) * 2798796415u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    h = (h ^ (h >> 13u)) * 3266489917u;
    return h ^ (h >> 16u);
}

// The factor on the display-encoded colour from the texture's variation map (after Lutz and Gilet 2026, "Real-time
// by-example texture synthesis and filtering using local statistics exchange", mean exchange). The map's gain evens the
// picture out; inside a brick, the inverse gain of a random other texel gives it that brick's colour.
fn map_gain(layers: f32, s: sampler, uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec3<f32> {
    let bits = layer_bits(layers);
    if bits < 2u { return vec3(1.0); }
    let layer = i32(bits >> 1u) - 1;
    let size = f32(LAYER_MAP_SIZE);
    let lod = 0.5 * log2(max(max(dot(gx, gx), dot(gy, gy)) * size * size, 1.0));
    var stops = (textureSampleLevel(variation_maps, s, uv, layer, lod).rgb - 0.5) * 4.0;
    // Gone before a pixel covers a brick: from afar the wall is its even mean.
    let near = 1.0 - smoothstep(2.5, 4.5, lod);
    if near > 0.0 {
        let level = i32(lod + 0.5);
        let texel = vec2<i32>(fract(uv) * f32(LAYER_MAP_SIZE >> u32(level)));
        let region = i32(textureLoad(variation_maps, texel, layer, level).a * 255.0 + 0.5);
        if region > 0 {
            let h = layer_hash(vec3(vec2<i32>(floor(uv)), region));
            let other = textureLoad(variation_maps, vec2(i32(h & 511u), i32((h >> 9u) & 511u)), layer, 0);
            if other.a > 0.0 { stops -= (other.rgb - 0.5) * 4.0 * near; }
            stops += vec3((f32((h >> 18u) & 255u) / 255.0 - 0.5) * 0.12 * near);
        }
    }
    return exp2(stops / 2.2);
}

// Weathering belongs to a stretch of the world, not a particular repeat of a picture.
// The mesh has no reliable top or ground line. Placed decals supply those contact marks.
fn layer_wear(world: vec3<f32>, upright: f32, footprint: f32, code: f32, layers: f32) -> vec3<f32> {
    let kind = (tile_bits(code) >> 2u) & 3u;
    let strength = layers_wear();
    if kind == 0u || strength <= 0.0 { return vec3(1.0); }

    let built = kind == 1u;
    let mapped = layer_bits(layers) > 1u || tile_stains(code);
    let broad = tile_octave(world + vec3(51.0), 19.0, footprint);
    let zones = tile_octave(world + vec3(11.0), 7.5, footprint);
    // Flat surfaces keep a quiet drift in hue. Avoid a field of circular dark spots on paving.
    let warmth = select(0.13, 0.042, built) * broad;
    let tone = select(0.22, 0.12, built) * (broad + 0.45 * zones);
    var runoff = 0.0;
    if upright > 0.0 {
        // Breaks between damp stretches, long fans of runoff and a few thin trails.
        // Vary the widths by blending fixed world fields, never by scaling absolute coordinates.
        let damp = smoothstep(-0.15, 0.25, zones + 0.42 * broad);
        let along = world * vec3(1.0, 1.0, 0.075);
        let fan = tile_octave(along + vec3(9.4), 0.48, footprint);
        let trail = tile_octave(along + vec3(32.8), 0.095, footprint);
        let flow = smoothstep(0.03, 0.48, fan + (0.25 + 0.55 * damp) * trail);
        runoff = upright * damp * (0.022 - 0.19 * flow);
    }
    let amount = strength * select(1.0, 0.62, mapped);
    let tint = vec3(warmth, 0.12 * warmth, -warmth);
    return exp2((vec3(tone + runoff) + tint) * amount);
}

// Open ground without joints: hex tiling (Mikkelsen 2022), without the turn, so mown stripes and relief stay right.
struct HexTile { a: vec2<f32>, b: vec2<f32>, c: vec2<f32>, w: vec3<f32> };
fn hex_offset(point: vec2<i32>, axes: vec2<f32>) -> vec2<f32> {
    let h = layer_hash(vec3(point, 7));
    return vec2(f32(h & 65535u), f32(h >> 16u)) / 65536.0 * axes;
}
fn layer_hexes(code: f32) -> bool { return tile_shifts(code) && tile_axis(code) < 2u; }
fn hex_tile(uv: vec2<f32>, size: vec2<f32>, code: f32) -> HexTile {
    let both = size.x == size.y || tile_axis(code) == 1u;
    let axes = select(select(vec2(1.0, 0.0), vec2(0.0, 1.0), size.y > size.x), vec2(1.0), both);
    let lattice = uv * 2.2 / max(tile_cell(code), 0.5);
    let skewed = vec2(lattice.x - lattice.y * 0.57735027, lattice.y * 1.15470054);
    let base = vec2<i32>(floor(skewed));
    let f = fract(skewed);
    var points = array<vec2<i32>, 3>(base, base + vec2(1, 0), base + vec2(0, 1));
    var w = vec3(1.0 - f.x - f.y, f.x, f.y);
    if f.x + f.y > 1.0 {
        points[0] = base + vec2(1, 1);
        w = vec3(f.x + f.y - 1.0, 1.0 - f.y, 1.0 - f.x);
    }
    w = pow(max(w, vec3(0.0)), vec3(6.0));
    w /= max(w.x + w.y + w.z, 1e-6);
    return HexTile(hex_offset(points[0], axes), hex_offset(points[1], axes), hex_offset(points[2], axes), w);
}
// The brighter read wins a little earlier, so the seams follow the picture.
fn hex_weights(tile: HexTile, a: vec3<f32>, b: vec3<f32>, c: vec3<f32>) -> vec3<f32> {
    let luma = vec3(0.3, 0.6, 0.1);
    let w = tile.w * (0.15 + vec3(dot(a, luma), dot(b, luma), dot(c, luma)));
    return w / max(w.x + w.y + w.z, 1e-6);
}
fn hex_strongest(tile: HexTile) -> vec2<f32> {
    if tile.w.x >= max(tile.w.y, tile.w.z) { return tile.a; }
    return select(tile.c, tile.b, tile.w.y >= tile.w.z);
}

// Only the tangent-space material pass consumes these. The other passes only need colour.
var<private> decal_slope: vec3<f32>;
var<private> decal_specular: vec2<f32>;

// The decals on this surface point, over its display-encoded colour. `wx` and `wy` are the pixel's steps in the world.
fn surface_decals(s: sampler, world: vec3<f32>, wx: vec3<f32>, wy: vec3<f32>, camera: vec3<f32>, bias: f32, base: vec3<f32>, detailed: bool) -> vec3<f32> {
    let cell = vec2<i32>(floor(world.xy / DECAL_CELL));
    let key = layer_hash(vec3(cell, 0));
    let slot = i32(key & 16383u);
    let head = textureLoad(decal_list, vec2(slot % DECAL_ROW, slot / DECAL_ROW), 0);
    let count = i32(head.y);
    var colour = base;
    if (u32(head.z) & (1u << ((key >> 14u) & 15u))) == 0u { return colour; }
    let plane = cross(wx, wy);
    let face = plane / max(length(plane), 1e-20);
    for (var i = 0; i < count; i++) {
        let at = i32(head.x) + i * 4;
        let row = at / DECAL_ROW;
        let col = at % DECAL_ROW;
        let centre = textureLoad(decal_list, vec2(col, row), 0);
        let d = world - centre.xyz;
        let right = textureLoad(decal_list, vec2(col + 1, row), 0);
        let u = dot(d, right.xyz);
        if abs(u) >= 0.5 { continue; }
        let up = textureLoad(decal_list, vec2(col + 2, row), 0);
        let v = dot(d, up.xyz);
        if abs(v) >= 0.5 { continue; }
        let normal = textureLoad(decal_list, vec2(col + 3, row), 0);
        // The far side of a thin wall lies within the depth too; it faces away from whoever sees it.
        if abs(dot(d, normal.xyz)) > 0.25 || abs(dot(face, normal.xyz)) < 0.75 || dot(camera - world, normal.xyz) <= 0.0 { continue; }
        let gx = vec2(dot(wx, right.xyz), -dot(wx, up.xyz)) * bias;
        let gy = vec2(dot(wy, right.xyz), -dot(wy, up.xyz)) * bias;
        let kind = i32(centre.w);
        var uv = vec2(u + 0.5, 0.5 - v);
        var detail = vec4(0.0);
        if up.w > 0.0 && detailed {
            // One shallow parallax step in metres. Clamp the slope at grazing angles and
            // stay inside the transparent border even with a repeating material sampler.
            let layer = i32(up.w) - 1;
            let h = textureSampleGrad(decal_pictures, s, uv, layer, gx, gy).a - 0.5;
            let view = camera - world;
            let ray = view / max(dot(view, normal.xyz), max(0.25 * length(view), 1e-5));
            uv += 0.012 * h * vec2(dot(ray, right.xyz), -dot(ray, up.xyz));
            if any(abs(uv - 0.5) >= vec2(0.5)) { continue; }
            detail = textureSampleGrad(decal_pictures, s, uv, layer, gx, gy);
        }
        let p = textureSampleGrad(decal_pictures, s, uv, kind & 127, gx, gy);
        let packed = u32(normal.w);
        let tint = vec3(f32(packed & 255u), f32((packed >> 8u) & 255u), f32(packed >> 16u)) / 255.0;
        let cover = p.a * right.w;
        if up.w > 0.0 && detailed {
            let xy = detail.rg * 2.0 - 1.0;
            let tilt = normalize(right.xyz) * xy.x - normalize(up.xyz) * xy.y;
            decal_slope = mix(decal_slope, tilt, cover);
            decal_specular = mix(decal_specular, vec2(detail.b, 1.0), cover);
        }
        if kind >= 128 {
            colour *= mix(vec3(1.0), p.rgb * tint, cover);
        } else {
            colour = mix(colour, p.rgb * tint, cover);
        }
    }
    return colour;
}

// A world surface's diffuse read with all of the above, for the passes that need nothing but the colour. The caller
// has checked `layer_varies(code, layers) || takes_decals(layers)`.
fn layered_diffuse(map: texture_2d<f32>, s: sampler, uv: vec2<f32>, world: vec3<f32>, camera: vec3<f32>, lod_bias: f32,
    code: f32, layers: f32) -> vec4<f32> {
    let bias = exp2(lod_bias);
    let gx = dpdx(uv) * bias;
    let gy = dpdy(uv) * bias;
    let wx = dpdx(world);
    let wy = dpdy(world);
    var texel: vec4<f32>;
    let varies = layer_varies(code, layers);
    if varies && layer_hexes(code) {
        let tile = hex_tile(uv, vec2<f32>(textureDimensions(map)), code);
        let a = textureSampleGrad(map, s, uv + tile.a, gx, gy);
        let b = textureSampleGrad(map, s, uv + tile.b, gx, gy);
        let c = textureSampleGrad(map, s, uv + tile.c, gx, gy);
        let w = hex_weights(tile, a.rgb, b.rgb, c.rgb);
        texel = a * w.x + b * w.y + c * w.z;
    } else {
        texel = textureSampleGrad(map, s, uv, gx, gy);
    }
    if varies {
        texel = vec4(texel.rgb * map_gain(layers, s, uv, gx, gy) * layer_wear(world, layer_upright(wx, wy), max(length(wx), length(wy)), code, layers), texel.a);
    }
    if takes_decals(layers) { texel = vec4(surface_decals(s, world, wx, wy, camera, bias, texel.rgb, false), texel.a); }
    return texel;
}
fn layer_upright(wx: vec3<f32>, wy: vec3<f32>) -> f32 {
    let plane = cross(wx, wy);
    return 1.0 - smoothstep(0.3, 0.7, abs(plane.z) / max(length(plane), 1e-20));
}
