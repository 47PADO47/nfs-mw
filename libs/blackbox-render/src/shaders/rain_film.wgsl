// Rain on the scenery beside the road; docs/specs/enhanced-wet-surfaces.md, "Scenery". Appended to `shadow_receiver.wgsl`
// by `shadow_receiver_source`, whose `shadow_data` carries the weather. Nothing here runs while `rain_falls` is false.
struct RainRoof { bounds: vec4<f32>, info: vec4<f32>, points: array<vec4<f32>, 8> };
const RAIN_HARD = 1u;
const RAIN_PLANT = 2u;
const RAIN_NEVER = 3u;

// Only the main view: captures and reflections keep the dry scenery. `capture` is `globals.fog_range.w`.
fn rain_falls(capture: f32) -> bool { return shadow_data.wet.x > 0.0 && capture < 0.5; }
// The finish that travels in the fraction of `TextureVariation::layer_code`.
fn rain_kind(layers: f32) -> u32 { return u32(fract(max(-layers, 0.0)) * 8.0 + 0.5); }
// Near enough to linear light for a sheen, and much cheaper than the exact curve over so much of the screen.
fn rain_linear(c: vec3<f32>) -> vec3<f32> { return c * c; }

fn rain_hash(p: vec3<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 1597334677u ^ bitcast<u32>(p.y) * 3812015801u ^ bitcast<u32>(p.z) * 2798796415u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    return f32((h ^ (h >> 13u)) & 65535u) / 65535.0;
}
fn rain_noise(p: vec3<f32>) -> f32 {
    let i = vec3<i32>(floor(p));
    let f = fract(p);
    let t = f * f * (vec3(3.0) - 2.0 * f);
    let low = mix(mix(rain_hash(i), rain_hash(i + vec3(1, 0, 0)), t.x),
        mix(rain_hash(i + vec3(0, 1, 0)), rain_hash(i + vec3(1, 1, 0)), t.x), t.y);
    let high = mix(mix(rain_hash(i + vec3(0, 0, 1)), rain_hash(i + vec3(1, 0, 1)), t.x),
        mix(rain_hash(i + vec3(0, 1, 1)), rain_hash(i + vec3(1, 1, 1)), t.x), t.y);
    return mix(low, high, t.z);
}
fn rain_patches(p: vec2<f32>) -> f32 {
    let i = vec3(vec2<i32>(floor(p)), 0);
    let f = fract(p);
    let t = f * f * (vec2(3.0) - 2.0 * f);
    return mix(mix(rain_hash(i), rain_hash(i + vec3(1, 0, 0)), t.x),
        mix(rain_hash(i + vec3(0, 1, 0)), rain_hash(i + vec3(1, 1, 0)), t.x), t.y);
}

// 1 in the open, 0 some metres inside a tunnel, garage or overpass.
fn rain_open(world: vec3<f32>) -> f32 {
    var open = 1.0;
    for (var i = 0u; i < u32(shadow_data.wet.w); i++) {
        let b = shadow_data.rain_roofs[i].bounds;
        if world.x < b.x || world.y < b.y || world.x > b.z || world.y > b.w { continue; }
        // A ceiling of zero covers every height.
        let ceiling = shadow_data.rain_roofs[i].info.x;
        if ceiling != 0.0 && world.z > ceiling { continue; }
        let corners = u32(shadow_data.rain_roofs[i].info.y);
        var inside = false;
        var edge = 1e6;
        let last = shadow_data.rain_roofs[i].points[(corners - 1u) / 2u];
        var d = select(last.xy, last.zw, (corners & 1u) == 0u);
        for (var c = 0u; c < corners; c++) {
            let pair = shadow_data.rain_roofs[i].points[c / 2u];
            let a = select(pair.xy, pair.zw, (c & 1u) == 1u);
            let side = d - a;
            let off = world.xy - a;
            if (a.y > world.y) != (d.y > world.y) && off.x < side.x * off.y / side.y { inside = !inside; }
            let near = off - side * clamp(dot(off, side) / max(dot(side, side), 1e-6), 0.0, 1.0);
            edge = min(edge, dot(near, near));
            d = a;
        }
        if inside { open = min(open, 1.0 - smoothstep(0.5, 5.0, sqrt(edge))); }
    }
    return open;
}

// How far a point of a wall is in a track, and the raised edges of the tracks, which catch the sky.
var<private> rain_track: f32;
var<private> rain_rim: f32;
// How wet the rain makes a surface: level ones most, walls less and in runs, undersides not at all.
fn rain_wetness(world: vec3<f32>, plane: vec3<f32>, kind: u32, footprint: f32) -> f32 {
    rain_rim = 0.0;
    if kind == RAIN_NEVER { return 0.0; }
    let up = plane.z;
    var wet = shadow_data.wet.x * smoothstep(-0.30, 0.10, up) * mix(0.78, 1.0, smoothstep(0.0, 0.75, up));
    if wet <= 0.0 { return 0.0; }
    wet *= rain_open(world);
    if kind == RAIN_PLANT { return wet; }
    // Ground dries in patches, the low spots last.
    let drying = shadow_data.rain_air.y;
    if up > 0.7 && drying > 0.0 {
        let damp = 0.65 * rain_patches(world.xy * 0.6) + 0.35 * rain_patches(world.xy * 2.1 + vec2(7.0));
        wet *= mix(1.0, 0.25 + 0.95 * smoothstep(0.34, 0.62, damp), drying);
    }
    if up > 0.7 { return wet; }
    // Water runs down a wall in tracks: broad ones, and close by the ragged threads they break into.
    let fine = 1.0 - smoothstep(0.06, 0.3, footprint);
    var runs = 0.60 * rain_noise(world * vec3(0.9, 0.9, 0.24)) + 0.20;
    if fine > 0.0 { runs += 0.42 * fine * (rain_noise(world * vec3(4.7, 4.7, 0.55) + vec3(17.0)) - 0.5); }
    // A wall that dries keeps its tracks longest.
    let dry = 0.05 * drying;
    let soft = 0.13 + min(footprint, 0.1);
    let track = smoothstep(0.49 + dry - soft, 0.49 + dry + soft, runs);
    let wall = 1.0 - smoothstep(0.3, 0.7, up);
    rain_track = track;
    rain_rim = 4.0 * track * (1.0 - track) * wall * fine;
    return wet * mix(1.0, 0.18 + 1.05 * track, wall);
}

// Thin puddles on level, porous ground: the road's patches (`pooled_coverage`), but fewer.
fn rain_pool(world: vec3<f32>, plane: vec3<f32>, kind: u32, wet: f32, footprint: f32) -> f32 {
    if kind != 0u || shadow_data.wet.y < 0.0 || plane.z < 0.985 { return 0.0; }
    let p = world.xy / max(shadow_data.wet.z * 0.6, 0.25);
    let field = 0.7 * rain_patches(p) + 0.3 * rain_patches(p * 3.7 + vec2(19.0));
    let edge = shadow_data.wet.y + 0.13;
    let width = 0.05 + 0.06 * shadow_data.rain_air.y + min(0.25 * footprint, 0.2);
    return smoothstep(edge - width, edge + width, field) * shadow_data.rain_air.x * wet
        * smoothstep(0.985, 0.996, plane.z);
}

// `gloss` is how much of a mirror the film is, `streak` how far lamps stretch towards the eye in it.
struct RainFilm { wet: f32, pool: f32, kind: u32, power: f32, gloss: f32, streak: f32, plane: vec3<f32> };
const NO_FILM = RainFilm(0.0, 0.0, 0u, 0.0, 0.0, 0.0, vec3<f32>(0.0));

// The film on a surface that faces `plane`, with `normal` its smooth or bumpy shading normal. Takes derivatives.
fn rain_film(world: vec3<f32>, plane: vec3<f32>, normal: vec3<f32>, kind: u32) -> RainFilm {
    let footprint = max(length(dpdx(world)), length(dpdy(world)));
    let n = normal / max(length(normal), 1e-4);
    let bumps = dot(dpdx(n), dpdx(n)) + dot(dpdy(n), dpdy(n));
    var film = NO_FILM;
    film.kind = kind;
    film.plane = plane;
    film.wet = rain_wetness(world, plane, kind, footprint);
    if film.wet <= 0.0 { return film; }
    if kind == RAIN_PLANT {
        film.gloss = 0.16;
        return film;
    }
    film.pool = rain_pool(world, plane, kind, film.wet, footprint);
    film.gloss = 0.85;
    var power = 48.0;
    if kind != RAIN_HARD {
        // Water lies unevenly on what soaks it up, and longer where it is level.
        let level = smoothstep(0.5, 0.95, plane.z);
        let blur = smoothstep(0.2, 0.9, footprint);
        var patches = 0.5;
        if plane.z < 0.5 { patches = rain_track; } else if blur < 1.0 { patches = mix(rain_patches(world.xy * 1.3), 0.5, blur); }
        film.gloss = mix(mix(0.70, 0.62, level) * (0.25 + 1.5 * patches), 1.0, film.pool);
        film.streak = 0.7 * level;
        power = mix(16.0, 220.0, film.pool);
    }
    // Bumps smaller than a pixel widen the image of a lamp, so that nothing sparkles.
    film.power = power / (1.0 + power * bumps);
    return film;
}

// A wet picture in the display encoding: water in the pores darkens it and deepens its colour.
fn rain_albedo(colour: vec3<f32>, film: RainFilm) -> vec3<f32> {
    var dark = mix(0.62, 0.70, smoothstep(0.3, 0.8, film.plane.z));
    if film.kind == RAIN_HARD { dark = 0.93; }
    if film.kind == RAIN_PLANT { dark = 0.90; }
    let grey = dot(colour, vec3(0.3, 0.6, 0.1));
    // Paint and other near-white parts of the ground have no open pores; a light wall is bare concrete.
    dark = mix(dark, 0.95, smoothstep(0.45, 0.70, grey) * smoothstep(0.5, 0.8, film.plane.z));
    return max(mix(vec3(grey), colour, 1.0 + 0.22 * film.wet), vec3(0.0)) * mix(1.0, dark, min(film.wet, 1.0));
}

struct RainLight { to_sun: vec3<f32>, sun: vec3<f32>, horizon: vec3<f32>, lamps: vec3<f32>, visibility: f32, ao: f32 };

// Lay the film over a finished surface colour (display encoding, before fog): a soft sheen of the sky at low angles, the
// sun and the lamps. `eye` is the way to the camera in metres.
fn rain_shine(surface: vec3<f32>, film: RainFilm, normal: vec3<f32>, eye: vec3<f32>, lit: RainLight) -> vec3<f32> {
    let distance = length(eye);
    let wet = min(film.wet, 1.0) * (1.0 - smoothstep(120.0, 300.0, distance));
    if wet * film.gloss <= 0.0 { return surface; }
    let v = eye / max(distance, 1e-4);
    // Many props have normals for soft shading that lean far from their faces, and cards are seen from both sides.
    var plane = film.plane;
    if dot(plane, v) < 0.0 { plane = -plane; }
    let shaped = normal / max(length(normal), 1e-4);
    let n = select(plane, shaped, dot(shaped, plane) > 0.8);
    let nv = clamp(abs(dot(n, v)), 0.0, 1.0);
    let level = smoothstep(0.6, 0.9, plane.z);
    // A rough film never reaches the mirror of a smooth one, however flat one looks at it.
    let edge = min(0.98 * pow(1.0 - nv, mix(mix(1.9, 3.2, smoothstep(0.3, 0.8, plane.z)), 5.0, smoothstep(0.75, 1.0, film.gloss))), mix(mix(0.50, 0.30, level), 0.98, smoothstep(0.35, 1.0, film.gloss)));
    // Running water is a skin of small waves that catches the sky from anywhere, most of all at its edges; so do the narrow
    // tops of walls and kerbs, where it gathers.
    let skin = 0.10 * (1.0 - smoothstep(0.90, 0.985, plane.z)) + 0.42 * rain_rim;
    let reflectance = (0.02 + edge + skin) * film.gloss * wet;
    let ray = reflect(-v, n);
    // Something always stands on the horizon of a town: the sky opens up above it.
    let haze = rain_linear(lit.horizon);
    var sky = mix(haze, vec3(dot(haze, vec3(0.3, 0.6, 0.1))), 0.35) * mix(mix(0.45, 0.12, smoothstep(0.3, 0.8, plane.z)), 1.0, smoothstep(-0.25, 0.45, ray.z));
    // Dark pores and gaps mirror little, so the sheen follows the picture instead of lying over it as a sheet. Far away
    // the rough parts of a field shade each other.
    let texture_share = clamp(6.0 * dot(surface, vec3(0.3, 0.6, 0.1)) - 0.1, 0.1, 1.6);
    // Leaves, soil and grass on the ground are too rough for a sheet of sky: only paler ground takes that.
    let bright = max(surface.r, max(surface.g, surface.b));
    let loose = level * smoothstep(0.12, 0.35, (bright - min(surface.r, min(surface.g, surface.b))) / max(bright, 0.02));
    sky *= 1.0 - 0.75 * loose * (1.0 - film.pool);
    sky *= mix(texture_share * (1.0 - 0.8 * smoothstep(40.0, 160.0, distance)), 1.0, film.pool);
    let night = rain_linear(mix(vec3(1.0), vec3(0.30, 0.35, 0.45), shadow_data.local_options.w));
    var shine = sky * night * reflectance * specular_occlusion(lit.ao, nv, mix(0.5, 0.1, film.gloss));
    if film.power <= 0.0 { return sqrt(rain_linear(surface) * (1.0 - reflectance) + shine); }
    if lit.visibility > 0.0 {
        let h = (v + lit.to_sun) / max(length(v + lit.to_sun), 1e-4);
        shine += rain_linear(lit.sun) * night * (pow(max(dot(n, h), 0.0), film.power) * (film.power + 2.0) / 50.0
            * lit.visibility * reflectance);
    }
    shine += lit.lamps * (shadow_data.rain_air.z * film.gloss * wet * (3.4 + 2.0 * edge) * mix(min(texture_share, 1.3), 1.0, max(film.pool, 0.35)));
    return sqrt(rain_linear(surface) * (1.0 - reflectance) * mix(1.0, 0.80, film.pool) + shine);
}
