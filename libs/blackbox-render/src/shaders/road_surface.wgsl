// Road surface detail and road paint (F8): docs/specs/road-surface-detail.md. Appended to `normal.wgsl`, whose
// material group, `light` uniform and `Output` it uses, and to the local lights of `shadow_receiver_source`. `shade`
// runs any of it only while one of the three options (detail, paint, variation) is on for a road material, so with all
// off nothing changes.
@group(1) @binding(16) var road_detail_texture: texture_2d_array<f32>;
// Paint coverage of the pixel being shaded (0 off the paint or with the paint option off), set by `shade` and read by
// `wet_surface` and the retroreflection.
var<private> road_paint: f32;
// The declared paint mask of a contract texture (diffuse alpha, docs/specs/road-surface-detail.md `"Paint mask channel`"),
// kept by `shade` before it puts the stand-in reflection mask in the alpha.
var<private> road_alpha_mask: f32;
// Decoding ranges of the detail texture (`gpu/normal/detail.rs`): signed slopes and roughness offsets.
const ROAD_SLOPE_RANGE: f32 = 0.6;
const ROAD_ROUGHNESS_RANGE: f32 = 0.25;
// Mean squared slope of the stock detail field at strength 1 (4 mm texels): the highlight widening that stands in for it
// once it has faded, so a distant road keeps the same average gloss. And the photographed surface's slope variance finer
// than a texel (0.206^2 at 1 mm less 0.083^2), which always widens it.
const ROAD_SLOPE_VARIANCE: f32 = 0.0069;
const ROAD_SUBTEXEL_VARIANCE: f32 = 0.0356;
// Hex-tiling lattice points per detail repeat, and how sharply a lattice point's own tap dominates its cell.
const ROAD_LATTICE: f32 = 2.5;
const ROAD_SHARPNESS: f32 = 3.0;
// Roughness of the paint itself: smoother than asphalt, rougher than a film of water.
const ROAD_PAINT_ROUGHNESS: f32 = 0.70;
// Retroreflection lobe: 1 - cos(4 degrees), the angle between light and eye at which it falls to 1/e.
const ROAD_RETRO_WIDTH: f32 = 0.002436;

struct RoadShading { roughness: f32, variance: f32 };

// How much of each effect the road being shaded shows (`RoadLook` in `blackbox-gfx`), set by `road_surface`.
struct RoadLook {
    // Tone, wheel paths, worn paint, stains.
    wear: vec4<f32>,
    // Skid marks, leaves, detail, brightness.
    more: vec4<f32>,
    // The factors on the asphalt's linear light.
    tint: vec3<f32>,
};
var<private> road_look: RoadLook;

// The look of the road's own place; along its join it comes out of look 0's.
fn road_look_at(world: vec2<f32>) -> RoadLook {
    let at = 4u * u32(uv_offset.road.x + 0.5);
    let own = RoadLook(light.looks[at], light.looks[at + 1u], vec3(1.0));
    let join = light.looks[at + 3u];
    let t = clamp(dot(world, join.xy) + join.z, 0.0, 1.0);
    if at == 0u || t >= 1.0 { return own; }
    return RoadLook(mix(light.looks[0], own.wear, t), mix(light.looks[1], own.more, t),
        mix(light.looks[at + 2u].rgb, vec3(1.0), t));
}

fn road_surface_on() -> bool {
    return uv_offset.material.y > 0.5 && (light.road.w > 0.5 || light.paint.x > 0.5 || light.variation.w > 0.5);
}

// Paint coverage of a display-encoded diffuse texel. In the stock strips the darkest channel of asphalt stays below
// 0.33 (99.9th percentile 0.32) while white paint reaches 0.45-0.68, and yellow paint has red and green 0.2-0.4 above
// blue where asphalt stays within 0.06 (docs/specs/road-surface-detail.md, "Measured inputs").
// The strips of the other looks are paler: concrete's darkest channel reaches 0.58 and its yellow cast 0.14, their paint
// 0.76 and 0.36.
fn road_paint_mask(c: vec3<f32>) -> f32 {
    if uv_offset.road.x > 0.5 {
        return max(smoothstep(0.55, 0.68, min(c.r, min(c.g, c.b))), smoothstep(0.17, 0.27, min(c.r, c.g) - c.b));
    }
    let white = smoothstep(0.34, 0.44, min(c.r, min(c.g, c.b)));
    let yellow = smoothstep(0.10, 0.18, min(c.r, c.g) - c.b) * smoothstep(0.30, 0.40, max(c.r, c.g));
    return max(white, yellow);
}

// How yellow a texel is, 1 in a yellow line.
fn road_yellowness(c: vec3<f32>) -> f32 {
    let excess = min(c.r, c.g) - c.b;
    if uv_offset.road.x > 0.5 { return smoothstep(0.17, 0.27, excess); }
    return smoothstep(0.10, 0.18, excess);
}

// Three values in [0, 1) per lattice point.
fn road_random(p: vec2<i32>) -> vec3<f32> {
    return vec3(wet_hash(p), wet_hash(p + vec2(71, 13)), wet_hash(p + vec2(29, 97)));
}

// One lattice point's tap: the field turned and shifted by the point's own random values. Returns the slope in the
// unturned frame (the field's gradient turns back with the transpose) and the roughness offset.
fn road_tap(st: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, point: vec2<i32>) -> vec3<f32> {
    let r = road_random(point);
    let angle = 6.2831853 * r.x;
    let turn = mat2x2<f32>(cos(angle), sin(angle), -sin(angle), cos(angle));
    let centre = vec2(f32(point.x) + 0.5 * f32(point.y), 0.8660254 * f32(point.y)) / ROAD_LATTICE;
    let p = turn * (st - centre) + centre + r.yz;
    let t = textureSampleGrad(road_detail_texture, material_sampler, p, 0, turn * gx, turn * gy);
    return vec3(transpose(turn) * (t.xy * ROAD_SLOPE_RANGE), t.z * ROAD_ROUGHNESS_RANGE);
}

// Detail field at `st` (repeats) with hex tiling: the three lattice points of the triangle around it each read the field
// at their own offset and turn, and the zero-mean taps blend with variance-preserving weights, so the repeat and the
// seams do not show and the blend does not flatten the relief.
fn road_detail(st: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> vec3<f32> {
    let lattice = st * ROAD_LATTICE;
    let skewed = vec2(lattice.x - lattice.y * 0.57735027, lattice.y * 1.15470054);
    let base = vec2<i32>(floor(skewed));
    let f = fract(skewed);
    var points = array<vec2<i32>, 3>(base, base + vec2(1, 0), base + vec2(0, 1));
    var w = vec3(1.0 - f.x - f.y, f.x, f.y);
    if f.x + f.y > 1.0 {
        points[0] = base + vec2(1, 1);
        w = vec3(f.x + f.y - 1.0, 1.0 - f.y, 1.0 - f.x);
    }
    w = pow(max(w, vec3(0.0)), vec3(ROAD_SHARPNESS));
    w /= max(w.x + w.y + w.z, 1e-6);
    let sum = road_tap(st, gx, gy, points[0]) * w.x + road_tap(st, gx, gy, points[1]) * w.y
        + road_tap(st, gx, gy, points[2]) * w.z;
    return sum / max(length(w), 1e-3);
}

// Detail, paint and variation of the pixel: perturbs the tangent-space normal `n`, the diffuse `tex` and specular
// `spec` (variation only), and returns the roughness changes. Derivatives are taken first: `shade` calls this in
// uniform control flow.
fn road_surface(in: Output, relief: Parallax, tex: ptr<function, vec4<f32>>, spec: ptr<function, vec4<f32>>,
    n: ptr<function, vec3<f32>>) -> RoadShading {
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let tx = dpdx(unit(in.tangent));
    let ty = dpdy(unit(in.tangent));
    // The paint mask: the declared alpha of a contract texture (`shade` keeps it), else the authored colour, before any
    // variation.
    var mask = 0.0;
    if uv_offset.material.y > 1.5 { mask = road_paint_mask((*tex).rgb); }
    if uv_offset.material.y > 2.5 { mask = road_alpha_mask; }
    var paint = 0.0;
    if light.paint.x > 0.5 { paint = mask; }
    road_paint = paint;
    var out = RoadShading(paint * min(ROAD_PAINT_ROUGHNESS - uv_offset.material.x, 0.0), 0.0);
    var detail_scale = 1.0;
    let place = road_place(in.uv, dx, dy, ux, uy, tx, ty);
    road_look = road_look_at(in.world.xy);
    let shade_factor = road_look.tint * road_look.more.w;
    if any(shade_factor != vec3(1.0)) {
        let shaded = (*tex).rgb * pow(max(shade_factor, vec3(0.0)), vec3(1.0 / 2.2));
        *tex = vec4(mix(shaded, (*tex).rgb, mask), (*tex).a);
    }
    road_marker_cover = 0.0;
    road_leaf_tilt = vec2(0.0);
    if light.variation.w > 0.5 {
        let v = road_variation(in.world.xy, place, mask, (*n).xy, relief, tex, spec);
        out.roughness += v.x;
        detail_scale = v.y;
        // Leaves curl a little (`road_leaves`).
        if any(road_leaf_tilt != vec2(0.0)) { *n = unit(*n + vec3(road_leaf_tilt, 0.0)); }
    }
    // Raised markers on the yellow centre lines (Road paint material).
    if light.paint.x > 0.5 && light.paint.z > 0.5 && uv_offset.material.y > 1.5 {
        // Seen at a grazing angle, the marker's 2 cm faces hide this much road behind it.
        let up = abs(dot(unit(globals.camera_pos.xyz - in.world), unit(*n)));
        let rise = clamp(ROAD_MARKER_HEIGHT * sqrt(max(1.0 - up * up, 0.0)) / max(up, 0.01), 0.0, 0.6);
        let marker = road_marker(in.uv, place, rise);
        if marker.x > 0.0 {
            *tex = vec4(mix((*tex).rgb, ROAD_MARKER_COLOUR, marker.x), (*tex).a);
            *n = unit(mix(*n, unit(vec3(marker.yz, 1.0)), marker.x));
            out.roughness += marker.x * (ROAD_MARKER_ROUGHNESS - uv_offset.material.x - out.roughness);
            road_paint = max(road_paint, marker.x);
            road_marker_cover = marker.x;
        }
    }
    let strength = light.road.x * detail_scale * road_look.more.z * select(1.0, 0.35, uv_offset.road.y > 0.5);
    if strength <= 0.0 { return out; }
    // Repeats per metre; parallax moves the lookup with the relief it shifted the authored textures by.
    let world = in.world.xy + relief.world.xy;
    let st = world * light.road.y;
    let gx = dx.xy * light.road.y;
    let gy = dy.xy * light.road.y;
    // Fade on the pixel's footprint in detail texels (area mean, as anisotropic filtering covers the long axis), on
    // distance and on steep geometry, where a top-down projection would stretch.
    let texel = 1.0 / (f32(textureDimensions(road_detail_texture).x) * light.road.y);
    let footprint = sqrt(length(cross(dx, dy)));
    let distance = length(in.world - globals.camera_pos.xyz);
    let fade = (1.0 - smoothstep(4.0, 24.0, footprint / texel))
        * (1.0 - smoothstep(0.5 * light.road.z, light.road.z, distance))
        * smoothstep(0.80, 0.95, unit(in.normal).z);
    let amount = strength * fade * (1.0 - paint);
    // Outside the filtered detail's support, the broad slope variance still widens the
    // highlight. Keep that variance and the renormalization but omit three anisotropic taps.
    var detail = vec3(0.0);
    if amount > 0.0 { detail = road_detail(st, gx, gy); }
    // A world slope tilts the normal against it, along the surface: as components of the tangent and binormal.
    let g = vec3(detail.xy, 0.0);
    let t = in.tangent;
    let b = in.binormal;
    let shift = vec2(-dot(g, t) / max(dot(t, t), 1e-8), -dot(g, b) / max(dot(b, b), 1e-8)) * amount;
    *n = unit(*n + vec3(shift, 0.0));
    out.roughness += detail.z * amount;
    out.variance = strength * strength * (ROAD_SUBTEXEL_VARIANCE + ROAD_SLOPE_VARIANCE * (1.0 - fade)) * (1.0 - paint);
    return out;
}

// Glass beads in road paint return light towards its source: a dry white line has a coefficient of retroreflected
// luminance of about 0.15-0.3 cd m^-2 lx^-1 (EN 1436), many times what a diffuse surface lit at a headlight's grazing
// angle gives. Each local light is reflected by its colour, without the cosine of diffuse light, in a narrow lobe around
// its own direction: only a light near the eye (the car's own headlights) reaches it. Water floods the beads.
fn road_retroreflection(world: vec3<f32>, normal: vec3<f32>, view: vec3<f32>, albedo: vec3<f32>) -> vec3<f32> {
    if shadow_data.local_options.x < 0.5 || light.paint.y <= 0.0 { return vec3(0.0); }
    let width = ROAD_RETRO_WIDTH * (1.0 + ROAD_MARKER_SPREAD * road_marker_cover);
    let sum = retro_incident(world, normal, view, width, false);
    // Water floods the beads of paint; a raised marker's cube corners stand above it and stay bright.
    let wet = mix(mix(1.0, 0.35, clamp(light.water.x, 0.0, 1.0) * rain_reach), 1.0, road_marker_cover);
    let retro = sum * light.paint.y * wet * (1.0 + ROAD_MARKER_GAIN * road_marker_cover);
    // Markers are compressed less: they are meant to read as bright points far down the road.
    return 2.0 * albedo * road_paint * retro / (vec3(1.0) + retro * mix(0.65, 0.06, road_marker_cover));
}


// Raised markers (Botts' dots): retroreflectors 10 cm long and as wide as the line, 2 cm high, every 8 m along a
// continuous yellow line of a marking strip (a centre line). The line is found in the diffuse, so any layout works.
const ROAD_MARKER_SPACING: f32 = 8.0;
const ROAD_MARKER_HALF: f32 = 0.05;
const ROAD_MARKER_HEIGHT: f32 = 0.02;
const ROAD_MARKER_COLOUR: vec3<f32> = vec3(0.80, 0.62, 0.12);
const ROAD_MARKER_ROUGHNESS: f32 = 0.35;
// Cube-corner reflectors return about 200 times what glass beads do: a 10 cm marker is rated at a few hundred mcd/lx,
// tens of thousands per square metre, and beaded paint at 100-300 mcd/m2/lx.
const ROAD_MARKER_GAIN: f32 = 200.0;
// Their lobe is this many times wider than paint's 4 degrees (about 12 degrees): the gap between the headlights and a
// game camera's eye is larger than a driver's.
const ROAD_MARKER_SPREAD: f32 = 8.0;
// Marker coverage of the pixel, for the retroreflection.
var<private> road_marker_cover: f32;

// Yellow paint at `uv` of the full-size level (a smaller level blurs a 3-texel line into the asphalt).
fn road_yellow(uv: vec2<f32>) -> f32 {
    let c = textureSampleGrad(diffuse_texture, material_sampler, uv, vec2(0.0), vec2(0.0));
    var yellow = road_yellowness(c.rgb);
    if uv_offset.material.y > 2.5 { yellow *= smoothstep(0.3, 0.6, c.a); }
    return yellow;
}

// Coverage and the dome's tilt (across, along) of the marker under the pixel.
fn road_marker(uv: vec2<f32>, place: RoadPlace, rise: f32) -> vec3<f32> {
    // Centre lines run along a strip's edge.
    if place.lane <= 0.0 || place.per_v <= 0.0 || min(place.u, 1.0 - place.u) > 0.12 { return vec3(0.0); }
    // Its length on screen: the top and its faces, which at a grazing angle hide `rise` metres of road behind it.
    let half = ROAD_MARKER_HALF + 0.5 * rise;
    // A whole number of markers per v (5 on a 40 m strip), placed in v: v is hundreds or thousands far down a road,
    // and v times the pixel's estimate of metres per v would scatter them by metres. They sit halfway between whole
    // fifths, as the strips' segment seams (where the line often jogs or breaks) fall on them.
    let per_unit = max(round(place.per_v / ROAD_MARKER_SPACING), 1.0);
    let index = floor(uv.y * per_unit) + 0.5;
    let dv = (uv.y - index / per_unit) * place.per_v;
    if abs(dv) > 2.0 * half + place.footprint { return vec3(0.0); }
    // On the line: yellow, on average, at the marker and 0.4 and 0.8 m before and after it at this place across, so a
    // line that runs along the road (worn gaps and worn specks allowed), not a hazard stripe across it. The marker takes
    // the line's width.
    let v0 = index / per_unit;
    let reach = 0.4 / place.per_v;
    var along_line = 0.0;
    for (var k = -2; k <= 2; k++) {
        along_line += 0.2 * road_yellow(vec2(uv.x, v0 + f32(k) * reach));
    }
    if along_line <= 0.3 { return vec3(0.0); }
    // Narrow: no yellow 35 cm to both sides, so not a wide hazard stripe at a shallow angle.
    let side = 0.35 / max(place.per_u, 0.5);
    let wide = min(road_yellow(vec2(uv.x - side, v0)), road_yellow(vec2(uv.x + side, v0)));
    let line = smoothstep(0.3, 0.6, along_line) * (1.0 - wide);
    let edge = max(0.5 * place.footprint, 0.004);
    let cover = (1.0 - smoothstep(-edge, edge, abs(dv) - half)) * line;
    return vec3(cover, 0.0, 0.35 * clamp(dv / half, -1.0, 1.0));
}

// Fallen leaves: a jittered world grid of 16 cm cells, each holding a leaf with a chance that follows where leaves
// gather (kerbs, gutters, lane edges, quiet parts of junctions; not the wheel paths) and large patches of more or fewer.
const ROAD_LEAF_CELL: f32 = 0.16;
// A leaf covers on average about 0.4 of its cell; leaves are on average 2.5 % lighter than the asphalt under them (but no
// lighter than 0.3), and the asphalt where they may lie takes back that difference and the contact shadows, so the
// road keeps its mean.
const ROAD_LEAF_AREA: f32 = 0.4;
const ROAD_LEAF_LIFT: f32 = 0.025;
// Contact shadows darken by up to this much over about this share of a leaf's area around it.
const ROAD_LEAF_SHADOW: f32 = 0.2;
const ROAD_LEAF_SHADOW_AREA: f32 = 0.6;
// The leaf's turn, size and hue are per cell; its tilt for the normal goes to `road_surface` here.
var<private> road_leaf_tilt: vec2<f32>;

fn road_leaf_colour(hue: f32) -> vec3<f32> {
    let brown = vec3(0.36, 0.22, 0.11);
    let ochre = vec3(0.58, 0.42, 0.14);
    let green = vec3(0.32, 0.34, 0.14);
    let dark = vec3(0.22, 0.14, 0.08);
    if hue < 0.35 { return mix(brown, dark, hue / 0.35); }
    if hue < 0.75 { return mix(brown, ochre, (hue - 0.35) / 0.4); }
    return mix(ochre, green, (hue - 0.75) / 0.25);
}

// Yellow and any paint at `uv` of the full-size level, for where leaves gather.
fn road_edge_paint(uv: vec2<f32>) -> vec2<f32> {
    let c = textureSampleGrad(diffuse_texture, material_sampler, uv, vec2(0.0), vec2(0.0));
    var paint = road_paint_mask(c.rgb);
    var yellow = road_yellowness(c.rgb);
    if uv_offset.material.y > 2.5 {
        paint = c.a;
        yellow *= smoothstep(0.3, 0.6, c.a);
    }
    return vec2(yellow, paint);
}

// Puts leaves on `colour` (display-encoded) and returns the roughness offset.
fn road_leaves(world: vec2<f32>, place: RoadPlace, path: f32, centre: f32, colour: ptr<function, vec3<f32>>) -> f32 {
    let fade = 1.0 - smoothstep(0.02, 0.06, place.footprint);
    if fade <= 0.0 { return 0.0; }
    // A strip edge counts fully as a kerb or gutter where no line is painted along it, less along a lane line (the
    // traffic each side sweeps it), and not at all along a yellow centre line.
    var lane_edge = 1.0 - smoothstep(0.04, 0.2, min(place.u, 1.0 - place.u));
    if uv_offset.material.y > 1.5 && lane_edge > 0.0 {
        let unit_u = floor(place.uv.x);
        let near = select(1.0, 0.0, place.u < 0.5);
        let a = road_edge_paint(vec2(unit_u + abs(near - 0.025), place.uv.y));
        let b = road_edge_paint(vec2(unit_u + abs(near - 0.04), place.uv.y));
        let line = max(a, b);
        lane_edge *= (1.0 - line.x) * (1.0 - 0.6 * line.y);
    }
    let other = (1.0 - place.lane) * (1.0 - place.junction);
    let weight = max(max(place.lane * (lane_edge + 0.25 * centre) * (1.0 - path), 0.6 * place.junction), 0.3 * other);
    let has_atlas = textureNumLayers(road_detail_texture) > 1u;
    let pocket = select(1.0, mix(0.23, 1.0, smoothstep(0.25, 0.72, road_noise(world, 1.8, 41.0))), has_atlas);
    let chance = pocket * clamp(weight, 0.0, 1.0) * smoothstep(0.2, 0.6, road_noise(world, 30.0, 21.0)) * 0.9 * road_look.more.y;
    if chance <= 0.0 { return 0.0; }
    // Leaves on pale concrete stay leaf-dark; the asphalt around them makes up the difference.
    let luma = max(road_luma(*colour), 1e-3);
    let reference = min(luma, 0.3);
    let excess = reference / luma * (1.0 + ROAD_LEAF_LIFT) - 1.0;
    // The asphalt where leaves may lie takes back the leaves' expected excess and their contact shadows.
    let expected = ROAD_LEAF_AREA * chance * fade;
    let lift = (ROAD_LEAF_SHADOW * ROAD_LEAF_SHADOW_AREA - excess) * expected / max(1.0 - expected, 0.1);
    let under = *colour * road_linear(select(lift, 0.0, has_atlas));
    let g = world / ROAD_LEAF_CELL;
    let base = vec2<i32>(floor(g - 0.5));
    var cover = 0.0;
    var shadow = 0.0;
    var leaf = vec3(0.0);
    var tilt = vec2(0.0);
    let edge = max(place.footprint, 0.002);
    for (var k = 0; k < 4; k++) {
        let cell = base + vec2(k % 2, k / 2);
        let r = road_random(cell + vec2(311, 173));
        if r.x > chance { continue; }
        let r2 = road_random(cell + vec2(97, 541));
        let centre_at = (vec2<f32>(cell) + 0.25 + 0.5 * r2.xy) * ROAD_LEAF_CELL;
        let angle = 6.2831853 * r.y;
        let axis = vec2(cos(angle), sin(angle));
        let size = ROAD_LEAF_CELL * (0.38 + 0.32 * r2.z);
        let p = vec2(dot(world - centre_at, axis), dot(world - centre_at, vec2(-axis.y, axis.x))) / size;
        if has_atlas {
            // Vary the size independently of the species and turn.
            let extent = size * (0.50 + 0.31 * r.z);
            let local = p * (0.5 * size / extent) + 0.5;
            if any(local <= vec2(0.0)) || any(local >= vec2(1.0)) { continue; }
            let tile = min(u32(wet_hash(cell + vec2(83, 419)) * 8.0), 7u);
            let uv = (vec2<f32>(f32(tile % 4u), f32(tile / 4u)) + local) * 0.25;
            let pixels = 0.25 * f32(textureDimensions(road_detail_texture).x);
            // Limit the filter to the transparent margin around this cutout.
            let lod = clamp(log2(pixels * edge / (2.0 * extent)), 0.0, max(0.0, log2(pixels) - 4.0));
            let stamp = textureSampleLevel(road_detail_texture, material_sampler, uv, 1, lod);
            let contact = textureSampleLevel(road_detail_texture, material_sampler, uv - vec2(0.003, 0.004), 1, lod);
            shadow = max(shadow, contact.a * 0.70);
            if stamp.a <= cover { continue; }
            cover = stamp.a;
            let pigment = stamp.rgb / max(stamp.a, 0.001);
            let muted = mix(vec3(road_luma(pigment)), pigment, 0.73);
            // Retain the artwork's veins and curled highlights even over pale paint.
            leaf = muted * clamp(0.34 + 1.15 * reference, 0.45, 0.77);
            tilt = (local.y - 0.5) * 0.26 * vec2(-axis.y, axis.x);
            continue;
        }
        // An almond outline, wider towards the stem, and a short stem.
        let x = clamp(p.x, -1.0, 1.0);
        let half_width = 0.42 * pow(max(1.0 - x * x, 0.0), 0.8) * (1.0 + 0.25 * x);
        let d = max(abs(p.y) - half_width, abs(p.x) - 1.0) * size;
        // A soft contact shadow just outside the outline, where the curled edges lift off the road.
        shadow = max(shadow, 1.0 - smoothstep(0.0, 0.3 * size + edge, d));
        let here = 1.0 - smoothstep(-edge, edge, d);
        if here <= cover { continue; }
        cover = here;
        let shade = 0.75 + 0.5 * r.z;
        // Weathered leaves: their hue a little towards grey, a darker midrib.
        let hue = mix(road_leaf_colour(fract(r.z * 7.31 + r2.x)), vec3(0.3), 0.4);
        let rib = (1.0 - smoothstep(0.03, 0.08, abs(p.y))) * step(abs(p.x), 0.85) * fade;
        leaf = hue / max(road_luma(hue), 1e-3) * reference * (1.0 + ROAD_LEAF_LIFT) * shade * (1.0 - 0.3 * rib);
        // Curled up at the edges, with a crease along the midrib.
        let curl = 0.5 * p.y - 0.15 * sign(p.y);
        tilt = curl * vec2(-axis.y, axis.x);
    }
    let damp = clamp(light.water.x, 0.0, 1.0) * rain_reach;
    leaf *= mix(1.0, 0.72, damp);
    cover *= fade;
    let ground = mix(*colour, under, fade) * road_linear(-ROAD_LEAF_SHADOW * shadow * fade);
    *colour = mix(ground, leaf, cover);
    road_leaf_tilt = tilt * cover;
    return cover * mix(-0.1, -0.4, damp);
}

// Noise shared by the wet and the dry response.
fn wet_hash(p:vec2<i32>)->f32 {
    var h = bitcast<u32>(p.x)*1597334677u ^ bitcast<u32>(p.y)*3812015801u;
    h = (h ^ (h>>16u))*2246822519u;
    return f32((h ^ (h>>13u)) & 65535u)/65535.0;
}
fn wet_noise(p:vec2<f32>)->f32 {
    let cell = vec2<i32>(floor(p));
    let f = fract(p);
    let t = f*f*(vec2(3.0)-2.0*f);
    return mix(mix(wet_hash(cell),wet_hash(cell+vec2(1,0)),t.x),
        mix(wet_hash(cell+vec2(0,1)),wet_hash(cell+vec2(1,1)),t.x),t.y);
}
// A compact wave packet stays inside its cell throughout the impact.
fn drop_wave(p:vec2<f32>, time:f32)->vec2<f32> {
    let cell = vec2<i32>(floor(p));
    let seed = wet_hash(cell);
    let delta = fract(p)-vec2(0.4+0.2*seed,0.4+0.2*wet_hash(cell+vec2(31,17)));
    let radius = length(delta);
    let age = fract(time+seed);
    let front = (radius-0.32*age)/0.075;
    let envelope = max(0.0,1.0-front*front)*age*(1.0-age);
    return delta/max(radius,0.001)*sin(6.283185*front)*envelope;
}

// The rain on scenery beside the road (`rain_film.wgsl`). Roads keep `wet_surface` alone. Sidewalks and plazas have its
// puddles too, but soak up more of the water than asphalt.
fn scenery_film(in: Output, n: vec3<f32>, opaque: bool) -> RainFilm {
    var film = NO_FILM;
    if !opaque || uv_offset.material.y > 0.5 || !rain_falls(globals.fog_range.w) { return film; }
    let plane = unit(in.normal);
    film = rain_film(in.world, plane, in.tangent*n.x+in.binormal*n.y+in.normal*n.z, rain_kind(uv_offset.material.w));
    if uv_offset.value.z > 0.5 {
        let level = smoothstep(0.82,0.90,plane.z);
        film.wet *= 1.0-0.4*level;
        film.pool *= 1.0-level;
        film.gloss *= 1.0-0.5*level;
    }
    return film;
}
// Water fills the relief of the normal map: partly as a film, all of it in a puddle.
fn film_normal(in: Output, bumpy: vec3<f32>, film: RainFilm) -> vec3<f32> {
    return mix(bumpy, unit(in.normal), max(0.4, film.pool));
}

// How much of the weather reaches the road: 1 in the open, 0 well inside a tunnel (`RenderBackend::set_sheltered_roads`).
// `light.shelter` is how many pieces there are and the circle that holds them; each piece is its two ends with how far in
// from the open they are, then its half width and height.
var<private> rain_reach: f32;
fn rain_exposure(world: vec3<f32>) -> f32 {
    if light.shelter.x < 0.5 || light.water.x <= 0.0 { return 1.0; }
    if distance(world.xy, light.shelter.yz) > light.shelter.w { return 1.0; }
    var depth = 0.0;
    for (var i = 0u; i < u32(light.shelter.x); i++) {
        let a = light.roofed[3u * i];
        let b = light.roofed[3u * i + 1u];
        let half = light.roofed[3u * i + 2u].xy;
        let along = b.xyz - a.xyz;
        let t = clamp(dot(world.xy - a.xy, along.xy) / max(dot(along.xy, along.xy), 1e-3), 0.0, 1.0);
        let off = world - (a.xyz + along * t);
        // A street over the tunnel is out in the rain.
        if abs(off.z) > half.y { continue; }
        depth = max(depth, mix(a.w, b.w, t) * (1.0 - smoothstep(half.x - 1.0, half.x + 1.0, length(off.xy))));
    }
    // Cars carry water in and wind blows it: the wet ends raggedly, some car lengths past the mouth.
    let ragged = depth + 14.0 * (wet_noise(world.xy * 0.22) + 0.35 * wet_noise(world.xy * 1.3) - 0.65);
    return 1.0 - smoothstep(6.0, 30.0, ragged) * smoothstep(0.0, 8.0, depth);
}
