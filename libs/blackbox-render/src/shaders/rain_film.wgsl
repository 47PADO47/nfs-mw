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

fn rain_hash(p: vec2<i32>) -> f32 {
    var h = bitcast<u32>(p.x) * 1597334677u ^ bitcast<u32>(p.y) * 3812015801u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    return f32((h ^ (h >> 13u)) & 65535u) / 65535.0;
}
fn rain_patches(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p));
    let f = fract(p);
    let t = f * f * (vec2(3.0) - 2.0 * f);
    return mix(mix(rain_hash(i), rain_hash(i + vec2(1, 0)), t.x),
        mix(rain_hash(i + vec2(0, 1)), rain_hash(i + vec2(1, 1)), t.x), t.y);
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

// How wet the rain makes a surface: level ones most, walls evenly a little less, undersides not at all.
fn rain_wetness(world: vec3<f32>, plane: vec3<f32>, kind: u32) -> f32 {
    if kind == RAIN_NEVER { return 0.0; }
    let up = plane.z;
    var wet = shadow_data.wet.x * smoothstep(-0.30, 0.10, up) * mix(0.72, 1.0, smoothstep(0.0, 0.75, up));
    if wet <= 0.0 { return 0.0; }
    wet *= rain_open(world);
    // Ground dries in patches, the low spots last.
    let drying = shadow_data.rain_air.y;
    if kind != RAIN_PLANT && up > 0.7 && drying > 0.0 {
        let damp = 0.65 * rain_patches(world.xy * 0.6) + 0.35 * rain_patches(world.xy * 2.1 + vec2(7.0));
        wet *= mix(1.0, 0.25 + 0.95 * smoothstep(0.34, 0.62, damp), drying);
    }
    return wet;
}

// `gloss` is how much of a mirror the film is, `streak` how far lamps stretch towards the eye in it.
struct RainFilm { wet: f32, kind: u32, power: f32, gloss: f32, streak: f32, plane: vec3<f32> };
const NO_FILM = RainFilm(0.0, 0u, 0.0, 0.0, 0.0, vec3<f32>(0.0));

// The film on a surface that faces `plane`, with `normal` its smooth or bumpy shading normal. Takes derivatives.
fn rain_film(world: vec3<f32>, plane: vec3<f32>, normal: vec3<f32>, kind: u32) -> RainFilm {
    let n = normal / max(length(normal), 1e-4);
    let bumps = dot(dpdx(n), dpdx(n)) + dot(dpdy(n), dpdy(n));
    var film = NO_FILM;
    film.kind = kind;
    film.plane = plane;
    film.wet = rain_wetness(world, plane, kind);
    if film.wet <= 0.0 { return film; }
    if kind == RAIN_PLANT {
        film.gloss = 0.16;
        return film;
    }
    // What soaks up water keeps a dull skin of it, a little more where it is level.
    let level = smoothstep(0.5, 0.95, plane.z);
    let hard = kind == RAIN_HARD;
    film.gloss = select(mix(0.30, 0.50, level), 0.70, hard);
    film.streak = select(0.7 * level, 0.0, hard);
    let power = select(16.0, 48.0, hard);
    // Bumps smaller than a pixel widen the image of a lamp, so that nothing sparkles.
    film.power = power / (1.0 + power * bumps);
    return film;
}

// A wet picture in the display encoding: water in the pores darkens it and deepens its colour.
fn rain_albedo(colour: vec3<f32>, film: RainFilm) -> vec3<f32> {
    var dark = 0.70;
    if film.kind == RAIN_HARD { dark = 0.93; }
    if film.kind == RAIN_PLANT { dark = 0.86; }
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
    // Leaves, soil and grass on the ground are the roughest; dark, bare ground is asphalt.
    let bright = max(surface.r, max(surface.g, surface.b));
    let loose = level * smoothstep(0.10, 0.30, (max(surface.r, surface.g) - surface.b) / max(bright, 0.02));
    let asphalt = level * (1.0 - loose) * (1.0 - smoothstep(0.30, 0.50, bright));
    // A rough film is no mirror, however flat one looks at it: it only pales a little along the surface. The bare shoulder
    // of a road shines between the road and the soil, so that the gloss eases off over it.
    let rim = 1.0 - nv;
    let reflectance = (0.02 + min(rim * rim * rim, 0.34)) * (1.0 + 0.9 * asphalt) * film.gloss * wet;
    let ray = reflect(-v, n);
    // Something always stands on the horizon of a town: the sky opens up above it.
    let haze = rain_linear(lit.horizon);
    var sky = mix(haze, vec3(dot(haze, vec3(0.3, 0.6, 0.1))), 0.35) * mix(0.15, 1.0, smoothstep(-0.25, 0.45, ray.z));
    // Dark pores and gaps mirror little, so the sheen follows the picture instead of lying over it as a sheet. Far away
    // the rough parts of a field shade each other.
    let texture_share = clamp(6.0 * dot(surface, vec3(0.3, 0.6, 0.1)) - 0.1, 0.1, 1.3);
    sky *= (1.0 - 0.6 * loose) * texture_share * (1.0 - 0.8 * smoothstep(40.0, 160.0, distance));
    let night = rain_linear(mix(vec3(1.0), vec3(0.30, 0.35, 0.45), shadow_data.local_options.w));
    var shine = sky * night * reflectance * specular_occlusion(lit.ao, nv, 0.4);
    if film.power <= 0.0 { return sqrt(rain_linear(surface) * (1.0 - reflectance) + shine); }
    if lit.visibility > 0.0 {
        let h = (v + lit.to_sun) / max(length(v + lit.to_sun), 1e-4);
        shine += rain_linear(lit.sun) * night * (pow(max(dot(n, h), 0.0), film.power) * (film.power + 2.0) / 50.0
            * lit.visibility * reflectance);
    }
    shine += lit.lamps * (shadow_data.rain_air.z * film.gloss * wet * 3.4 * mix(texture_share, 1.0, 0.35));
    return sqrt(rain_linear(surface) * (1.0 - reflectance) + shine);
}
