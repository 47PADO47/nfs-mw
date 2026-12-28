// Falling rain, drop by drop. A drop has a place in the world: `origin` says where the world's grid of a layer lies from
// the camera, so moving or turning the camera only changes which part of the rain it sees.
struct Light {
    place: vec4<f32>,      // from the camera, range
    direction: vec4<f32>,  // outer cosine
    colour: vec4<f32>,     // inner cosine
};
struct Roof {
    bounds: vec4<f32>,     // from the camera
    info: vec4<f32>,       // height from the camera, corners, 1 when it covers every height
    points: array<vec4<f32>, 8>,
};
struct Rain {
    clip: mat4x4<f32>,     // of places from the camera
    place: mat4x4<f32>,    // and back
    ahead: vec4<f32>,      // where the camera looks, level; height of the road from the camera
    screen: vec4<f32>,     // width, height, pixels a metre is wide one metre away, distance of the near plane
    weather: vec4<f32>,    // amount, night, time, gusts
    light: vec4<f32>,      // colour of the air's light; number of lights
    splash: vec4<f32>,     // origin of the splashes' grid; number of roofs; number of veils
    air: vec4<f32>,        // origin of the gusts' grid; speed of the player
    haze: vec4<f32>,       // colour of the air at the horizon; how even the distant rain is
    streak: array<vec4<f32>, 8>,  // of each group: its direction, as long as a second of it
    layers: array<vec4<f32>, 4>,  // sides of the box; first drop
    origin: array<vec4<f32>, 32>, // group after group for each layer
    lights: array<Light, 24>,
    roofs: array<Roof, 16>,
};
@group(0) @binding(0) var<uniform> rain: Rain;
@group(0) @binding(1) var depth: texture_depth_2d;

struct Streak {
    @builtin(position) at: vec4<f32>,
    // Across, from -1 to 1; along, from 0 to 1.
    @location(0) uv: vec2<f32>,
    // One over the distance along the view, straight on the screen.
    @location(1) near: f32,
    @location(2) @interpolate(flat) colour: vec4<f32>,
    // Kind, own number, columns or half width, length of a streak in its patch.
    @location(3) @interpolate(flat) kind: vec4<f32>,
};

const SINGLE = 0.0;
const PATCH = 1.0;
const SPLASH = 2.0;
// Share of the veils that is drawn where they are even.
const EVEN_VEILS = 0.4;
// How much of the perspective of parallel streaks is kept. All of it would make a star of them when the camera looks down.
const FAN = 0.35;
const GONE = vec4<f32>(0.0, 0.0, -1.0, 1.0);

fn random(p: vec3<u32>) -> vec3<f32> {
    var v = p * 1664525u + 1013904223u;
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    v ^= v >> vec3(16u);
    v.x += v.y * v.z; v.y += v.z * v.x; v.z += v.x * v.y;
    return vec3<f32>(v >> vec3(8u)) / 16777216.0;
}

// Slow fronts of thicker and thinner rain that blow over the ground, about 1 on average.
fn gust(at: vec2<f32>) -> f32 {
    let p = (at + rain.air.xy) * (6.2831853 / 512.0);
    let wave = sin(p.x * 7.0 + 1.3 * sin(p.y * 4.0)) * sin(p.y * 6.0 + 1.7 * sin(p.x * 3.0)) + 0.5 * sin(p.x * 13.0 - p.y * 11.0);
    return max(0.15, 1.0 + 0.75 * rain.weather.w * wave);
}

// The same for the even distant rain: broader and gentler.
fn wide_gust(at: vec2<f32>) -> f32 {
    let p = (at + rain.air.xy) * (6.2831853 / 512.0);
    return 1.0 + 0.22 * rain.weather.w * sin(p.x * 3.0 + 1.1 * sin(p.y * 2.0)) * sin(p.y * 2.0 + 1.3 * sin(p.x));
}

fn under_roof(p: vec3<f32>) -> bool {
    let count = u32(rain.splash.z);
    for (var i = 0u; i < count; i++) {
        let b = rain.roofs[i].bounds;
        if p.x < b.x || p.y < b.y || p.x > b.z || p.y > b.w { continue; }
        if rain.roofs[i].info.z < 0.5 && p.z > rain.roofs[i].info.x { continue; }
        let corners = u32(rain.roofs[i].info.y);
        var inside = false;
        var before = corners - 1u;
        for (var c = 0u; c < corners; c++) {
            let a4 = rain.roofs[i].points[c / 2u]; let a = select(a4.xy, a4.zw, (c & 1u) == 1u);
            let d4 = rain.roofs[i].points[before / 2u]; let d = select(d4.xy, d4.zw, (before & 1u) == 1u);
            if (a.y > p.y) != (d.y > p.y) && p.x < (d.x - a.x) * (p.y - a.y) / (d.y - a.y) + a.x { inside = !inside; }
            before = c;
        }
        if inside { return true; }
    }
    return false;
}

// What lamps give to water at `p`. A drop sends most of the light on, so it is brightest before a lamp.
fn lamps(p: vec3<f32>) -> vec3<f32> {
    var sum = vec3(0.0);
    let view = normalize(p);
    let count = u32(rain.light.w);
    for (var i = 0u; i < count; i++) {
        let lamp = rain.lights[i];
        let ray = p - lamp.place.xyz;
        let square = dot(ray, ray);
        let range = lamp.place.w;
        if square >= range * range { continue; }
        let dir = ray / sqrt(max(square, 0.01));
        let cone = smoothstep(lamp.direction.w, lamp.colour.w, dot(dir, lamp.direction.xyz));
        if cone <= 0.0 { continue; }
        // Right beside a lamp a single drop would light up as a line of its own.
        let edge = (1.0 - square / (range * range)) * smoothstep(0.4, 5.0, square);
        let toward = max(-dot(view, dir), 0.0);
        sum += lamp.colour.rgb * (cone * edge * edge * (0.22 + 2.2 * pow(toward, 5.0)) / (1.0 + square * 0.02));
    }
    return sum;
}

fn lit(p: vec3<f32>) -> vec3<f32> {
    return rain.light.rgb * mix(1.0, 2.3, rain.weather.y) + lamps(p) * mix(0.45, 1.5, rain.weather.y);
}

fn pixel(p: vec4<f32>) -> vec2<f32> {
    return (p.xy / p.w * vec2(0.5, -0.5) + 0.5) * rain.screen.xy;
}

fn corner(at: vec2<f32>) -> vec4<f32> {
    return vec4((at / rain.screen.xy - 0.5) * vec2(2.0, -2.0), 0.5, 1.0);
}

// A line on the screen from one place to another, `half_width` pixels to either side.
fn line(vertex: u32, a: vec4<f32>, b: vec4<f32>, half_width: f32, out: ptr<function, Streak>) {
    let from_px = pixel(a); let to_px = pixel(b);
    let along = (to_px - from_px) / max(distance(from_px, to_px), 0.001);
    let across = vec2(-along.y, along.x);
    let side = select(-1.0, 1.0, (vertex & 1u) == 1u);
    let end = (vertex >> 1u) == 1u;
    (*out).at = corner(select(from_px, to_px, end) + across * side * half_width);
    (*out).uv = vec2(side, select(0.0, 1.0, end));
    (*out).near = select(1.0 / a.w, 1.0 / b.w, end);
}

@vertex fn vs_drop(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Streak {
    var out: Streak;
    out.at = GONE;
    var layer = 0u;
    for (var l = 1u; l < 4u; l++) { if index >= u32(rain.layers[l].w) { layer = l; } }
    let own = index - u32(rain.layers[layer].w);
    let group = own % 8u;
    let size = rain.layers[layer].xyz;
    let half_box = size * 0.5;
    // The box lies ahead of the camera. It picks drops out of the world's endless grid and moves none.
    let middle = vec3(rain.ahead.xy * (half_box.x * 0.78), size.z * 0.12);
    var place = random(vec3(own, layer, 7u));
    // Chance alone would bunch the veils up. These are spread out, also those of one group, by less than their distance.
    if layer == 3u { place = fract((place - 0.5) * vec3(0.07, 0.07, 0.25) + f32(own / 8u) * vec3(0.8191725, 0.6710436, 0.5497005) + f32(group) * vec3(0.7548777, 0.5698403, 0.3819660)); }
    let offset = fract(place + rain.origin[layer * 8u + group].xyz - (middle - half_box) / size) * size + middle - half_box;
    let rim = min(1.0 - abs(offset - middle) / half_box, vec3(1.0));
    let away = length(offset);
    var shown = saturate(min(rim.x, min(rim.y, rim.z)) * 5.0);
    let own_look = random(vec3(own, layer, 91u));
    let fall = rain.streak[group].xyz;
    let pace = length(fall);
    let storm = rain.weather.x;
    // Nearer than this a drop is out of focus. At speed the nearest would be bars across the picture.
    let clear = array<f32, 4>(1.4, 5.0, 14.0, 26.0)[layer] * (1.0 + rain.air.z / array<f32, 4>(70.0, 160.0, 400.0, 400.0)[layer]);
    shown *= smoothstep(clear * 0.6, clear * 1.5, away);
    if shown <= 0.0 { return out; }

    // Seconds the eye holds a drop.
    let open = mix(0.034, 0.046, storm) * (0.75 + 0.5 * own_look.x);
    var trail = fall * open;
    let even = rain.haze.w;
    // The large even veils overlap many times over: fewer and denser ones look the same and cost less.
    var dense = 1.0;
    if layer == 3u {
        let kept = mix(1.0, EVEN_VEILS, even);
        shown *= saturate((kept - f32(own) / rain.splash.w) * 20.0 + 1.0 - 0.5 * even);
        if shown <= 0.0 { return out; }
        dense = 1.0 / kept;
    }
    if layer == 3u { trail = fall / pace * (5.0 + 4.0 * own_look.x) * (1.0 + 0.9 * even); }
    var a = rain.clip * vec4(offset - trail * 0.5, 1.0);
    var b = rain.clip * vec4(offset + trail * 0.5, 1.0);
    if min(a.w, b.w) < 0.35 { return out; }
    let centre = rain.clip * vec4(offset, 1.0);
    let step = rain.clip * vec4(trail, 0.0);
    let half_step = 0.5 * (step.xy - centre.xy / centre.w * step.w * FAN) / centre.w;
    a = vec4((centre.xy / centre.w - half_step) * a.w, a.zw);
    b = vec4((centre.xy / centre.w + half_step) * b.w, b.zw);
    let long = distance(pixel(a), pixel(b));
    let scale = rain.screen.y / 2160.0;
    let w = 0.5 * (a.w + b.w);
    if max(a.x / a.w, b.x / b.w) < -1.2 || min(a.x / a.w, b.x / b.w) > 1.2 { return out; }
    if under_roof(offset) { return out; }
    if layer == 3u {
        // A hanging veil of all the drops too fine and too far to see one by one, thicker over the road where they break.
        let wide = (2.6 + 2.4 * own_look.y) * (1.0 + 0.8 * even) * rain.screen.z / w;
        shown *= smoothstep(0.10, 0.5, long * w / (rain.screen.z * length(trail)));
        let height = offset.z - rain.ahead.z;
        let low = 1.0 + 0.4 * exp(-max(height, 0.0) / 2.5);
        // Even rain thins out towards the ground, so that no lower edge shows.
        let part = mix(gust(offset.xy) * low, wide_gust(offset.xy) * smoothstep(-6.0, 14.0, height) * 0.6, even) * dense;
        // Water is greyer than the air.
        let haze = mix(rain.haze.rgb, vec3(dot(rain.haze.rgb, vec3(1.0 / 3.0))), 0.8);
        let colour = mix(rain.light.rgb, haze * 1.25, even);
        line(vertex, a, b, wide, &out);
        out.colour = vec4(colour + lamps(offset) * 0.35, shown * part * mix(0.03, 0.12, storm * storm));
        out.kind = vec4(PATCH, own_look.z * 97.0, even, 0.0);
        return out;
    }
    // Drops of 2 to 5 mm. The few nearest are out of focus: wide and faint.
    let size_share = f32(group) / 7.0;
    let thick = mix(0.0009, 0.0021, size_share * 0.6 + own_look.y * 0.4);
    let real = 2.0 * thick * rain.screen.z / w;
    let blur = select(0.0, 9.0 * scale * saturate(4.5 / w), layer == 0u);
    let drawn = max(real, max(1.15 * scale, 1.0)) + blur;
    if layer == 0u && own_look.z > 0.45 { return out; }
    // A streak that comes straight at the camera would be a speck, and rain has none.
    shown *= smoothstep(10.0, 34.0, long / drawn);
    // What is finer than a pixel is as much fainter.
    shown *= pow(real / drawn, mix(0.62, 0.48, storm));
    // Few drops catch the light well.
    shown *= mix(0.35, 1.0, own_look.y * own_look.y);
    if shown < 0.004 { return out; }
    out.colour = vec4(lit(offset), 0.0);
    line(vertex, a, b, drawn * 0.5 + 0.75, &out);
    out.kind = vec4(SINGLE, own_look.z, (drawn * 0.5 + 0.75) / (drawn * 0.5), 0.0);
    // Before a ground that rushes past, the same streaks would hardly show.
    let seen = 1.0 + array<f32, 3>(0.0, 0.7, 0.9)[layer] * smoothstep(5.0, 45.0, rain.air.z);
    out.colour.a = shown * mix(1.0, gust(offset.xy), 0.6) * array<f32, 3>(0.40, 0.62, 0.68)[layer] * seen;
    return out;
}

fn scene(at: vec2<f32>) -> f32 {
    let size = vec2<f32>(textureDimensions(depth));
    let z = textureLoad(depth, vec2<i32>(clamp(at / rain.screen.xy, vec2(0.0), vec2(0.99999)) * size), 0);
    return z;
}

// Where drops break on the road: the ground at a fixed place in the world, found in the picture's own depth.
@vertex fn vs_splash(@builtin(vertex_index) vertex: u32, @builtin(instance_index) index: u32) -> Streak {
    var out: Streak;
    out.at = GONE;
    let own = random(vec3(index, 5u, 3u));
    let life = 0.09 + 0.06 * own.y;
    let beat = rain.weather.z / (life * 1.25) + own.x * 9.0;
    let age = fract(beat) * 1.25;
    if age >= 1.0 { return out; }
    let side = 34.0;
    let middle = rain.ahead.xy * 15.0;
    let hit = random(vec3(index, u32(floor(beat)), 17u));
    let ground = fract(hit.xy + rain.splash.xy - (middle - side * 0.5) / side) * side + middle - side * 0.5;
    var z = rain.ahead.z;
    var found = vec3(0.0);
    for (var i = 0; i < 4; i++) {
        let clip = rain.clip * vec4(ground, z, 1.0);
        if clip.w < 0.5 || any(abs(clip.xy) > vec2(clip.w)) { return out; }
        let at = pixel(clip);
        let seen = scene(at);
        if seen <= 0.0 { return out; }
        let back = rain.place * vec4((at / rain.screen.xy - 0.5) * vec2(2.0, -2.0), seen, 1.0);
        found = back.xyz / back.w;
        z = found.z;
    }
    let from_car = length(ground);
    if distance(found.xy, ground) > 0.12 + 0.012 * from_car || abs(z - rain.ahead.z) > 0.30 + 0.11 * from_car { return out; }
    if under_roof(vec3(ground, z + 0.3)) { return out; }
    let foot = rain.clip * vec4(ground, z, 1.0);
    let top = rain.clip * vec4(ground, z + 0.035 + 0.035 * hit.z, 1.0);
    let high = distance(pixel(foot), pixel(top));
    if high < 2.0 { return out; }
    line(vertex, foot, top, high * 0.85, &out);
    let rim = 1.0 - length(ground - middle) / (side * 0.5);
    out.kind = vec4(SPLASH, hit.z * 57.0, age, high);
    out.colour = vec4(lit(vec3(ground, z + 0.1)), saturate(rim * 3.0) * smoothstep(2.0, 5.0, high) * (0.26 + 0.30 * own.z));
    return out;
}

fn cell(p: vec2<f32>) -> f32 {
    let q = fract(p * vec2(0.1031, 0.0973));
    let t = q + dot(q, q.yx + vec2(19.19));
    return fract((t.x + t.y) * t.x * 13.7);
}

// Soft, uneven threads along the fall, never single drops.
fn patch_cover(in: Streak) -> f32 {
    let edge = 1.0 - in.uv.x * in.uv.x;
    var ends = 4.0 * in.uv.y * (1.0 - in.uv.y);
    ends *= mix(1.0, ends, in.kind.z);
    let x = in.uv.x * 5.0 + in.kind.y;
    let threads = 0.5 + 0.22 * sin(x * 2.3 + 1.7 * sin(in.uv.y * 3.0 + in.kind.y)) + 0.16 * sin(x * 5.9 + in.kind.y * 3.0) + 0.10 * sin(x * 13.1);
    return edge * edge * ends * mix(threads, 0.5, 0.35 * in.kind.z);
}

// A ring that widens on the wet road, and a low crown of a few fine drops.
fn splash_cover(in: Streak) -> f32 {
    let age = in.kind.z;
    let px = 1.0 / in.kind.w;
    var cover = 0.0;
    for (var i = 0; i < 4; i++) {
        let r = vec2(cell(vec2(f32(i) * 3.7 + 1.0, in.kind.y)), cell(vec2(in.kind.y * 1.3, f32(i) * 5.3 + 2.0)));
        let reach = (f32(i) - 1.5) / 1.5 * (0.4 + 0.4 * r.x);
        let at = vec2(reach * sqrt(age), (0.6 + 2.4 * r.y) * age * (1.0 - age) + 0.08);
        let d = (in.uv - at) / vec2(0.7, 1.8);
        let radius = 0.04 + 0.03 * r.x;
        let shown = max(radius, px);
        cover += 0.7 * (1.0 - smoothstep(shown * 0.3, shown, length(d))) * radius / shown;
    }
    let out_to = 0.15 + 0.75 * sqrt(age);
    let foot = length((in.uv - vec2(0.0, 0.14)) / vec2(1.0, 0.13));
    let ring = (foot - out_to) / (0.10 + px);
    cover += 0.6 * exp(-ring * ring) * (1.0 - age);
    return min(cover, 1.0) * (1.0 - age * age);
}

fn drop_colour(in: Streak) -> vec4<f32> {
    let behind = scene(in.at.xy);
    // Most of a veil hangs behind the road and the walls.
    if in.kind.x == PATCH && rain.screen.w * in.near <= behind { discard; }
    var cover = 0.0;
    if in.kind.x == SINGLE {
        let across = in.uv.x * in.kind.z;
        cover = exp(-1.6 * across * across) * smoothstep(0.0, 0.4, in.uv.y) * smoothstep(0.0, 0.4, 1.0 - in.uv.y);
    } else if in.kind.x == PATCH {
        cover = patch_cover(in);
    } else {
        cover = splash_cover(in);
    }
    cover *= in.colour.a;
    if cover < 0.002 { discard; }
    if in.kind.x != SPLASH {
        // Soft where it goes behind something.
        let here = 1.0 / in.near;
        let there = rain.screen.w / max(behind, 0.0000001);
        cover *= saturate((there - here) / select(0.25, 6.0 + 24.0 * in.kind.z, in.kind.x == PATCH));
        // By day the sky is as bright as the water before it.
        cover *= select(1.0, mix(0.35, 1.0, max(rain.weather.y, select(0.0, in.kind.z, in.kind.x == PATCH))), behind <= 0.0);
        if cover < 0.002 { discard; }
    }
    return vec4(in.colour.rgb, min(cover, 0.95));
}

@fragment fn fs_main(in: Streak) -> @location(0) vec4<f32> { return drop_colour(in); }
@fragment fn fs_main_srgb(in: Streak) -> @location(0) vec4<f32> {
    let c = drop_colour(in);
    let v = max(c.rgb, vec3(0.0));
    return vec4(select(pow((v + 0.055) / 1.055, vec3(2.4)), v / 12.92, v <= vec3(0.04045)), c.a);
}
