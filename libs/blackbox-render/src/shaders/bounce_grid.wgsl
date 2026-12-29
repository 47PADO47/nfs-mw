// Performance mode's single-bounce irradiance field. See docs/bounce-grid.md. One workgroup refreshes one
// world position. Fixed directions keep the estimate steady as long as geometry and lights stay put.
struct Probe {
    address: vec4<i32>, // integer world location, update frame plus one (zero means empty)
    irradiance: array<vec4<f32>, 6>, // positive then negative along each axis
    distance: array<vec2<f32>, 8>, // E[d], E[d^2] by octant, in units of grid spacing
};
struct Field {
    ready: u32,
    probes: array<Probe>,
};
@group(0) @binding(5) var<storage, read_write> field: Field;
const STRIDE = array<f32, 3>(1.0, 3.0, 9.0);
const OFFSET = vec3<f32>(0.39, 0.23, 0.47);
fn probe_index(cell: vec3<i32>, level: u32) -> u32 {
    let size = vec3<i32>(24, 24, 12);
    let at = vec3<u32>(((cell % size) + size) % size);
    return at.x + 24u * (at.y + 24u * (at.z + 12u * level));
}

var<workgroup> samples: array<vec4<f32>, 64>;
var<workgroup> directions: array<vec3<f32>, 64>;
var<workgroup> resident: u32;

@compute @workgroup_size(64)
fn update_grid(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
    // All columns on each frame, staggering the altitude so an entire floor never updates together.
    let level = group.z % 3u;
    let spacing = STRIDE[level];
    let centre = vec3<i32>(floor(bounce.camera.xyz / spacing - OFFSET));
    let xy = centre.xy + vec2<i32>(group.xy) - 11;
    let turn = i32(bounce.sampling.z);
    let low = centre.z - 5;
    let slice = ((xy.x * 5 + xy.y * 7 + turn - low + i32(group.z / 3u)) % 12 + 12) % 12;
    let cell = vec3<i32>(xy, low + slice);
    let at = probe_index(cell, level);
    if all(group == vec3<u32>(0)) && lane == 0u {
        field.ready = 1u;
    }
    // On a scroll, the extra groups cover the remaining heights. Each owns a distinct slot.
    // Only slots entering the grid need filling. After a cut the cleared tags force a full sweep.
    if group.z >= 3u {
        if lane == 0u {
            let tag = field.probes[at].address;
            resident = select(0u, 1u, tag.w != 0 && all(tag.xyz == cell));
        }
        if workgroupUniformLoad(&resident) != 0u { return; }
    }
    let origin = (vec3<f32>(cell) + OFFSET) * spacing;
    let z = (f32(lane) + 0.5) / 32.0 - 1.0;
    let angle = f32(lane) * 2.39996323;
    let dir = vec3<f32>(sqrt(1.0 - z * z) * vec2<f32>(cos(angle), sin(angle)), z);
    directions[lane] = dir;
    let hit = gather(origin, dir);
    samples[lane] = vec4<f32>(hit.rgb, min(hit.a / spacing, 2.0));
    workgroupBarrier();

    // Six cosine-weighted colour lobes and eight narrower visibility lobes.
    if lane < 6u {
        var energy = vec4<f32>(0.0);
        for (var i = 0u; i < 64u; i++) {
            let cosine = directions[i][lane / 2u] * select(1.0, -1.0, (lane & 1u) != 0u);
            energy += vec4<f32>(samples[i].rgb, 1.0) * max(cosine, 0.0);
        }
        field.probes[at].irradiance[lane] = energy / energy.a;
    }
    if lane >= 6u && lane < 14u {
        let octant = lane - 6u;
        let towards = select(vec3<f32>(-1.0), vec3<f32>(1.0), (vec3<u32>(octant) & vec3<u32>(1,2,4)) != vec3<u32>(0));
        var moments = vec3<f32>(0.0);
        for (var i = 0u; i < 64u; i++) {
            let c = max(dot(directions[i], towards) * 0.57735027, 0.0);
            let d = samples[i].a;
            let c4 = c*c*c*c;
            moments += vec3<f32>(d, d*d, 1.0) * c4*c4*c4;
        }
        field.probes[at].distance[octant] = moments.xy / moments.z;
    }
    if lane == 0u { field.probes[at].address = vec4<i32>(cell, turn + 1); }
}

fn probe_light(point: vec3<f32>, normal: vec3<f32>, level: u32, fallback: vec3<f32>) -> vec3<f32> {
    let coordinate = point / STRIDE[level] - OFFSET + normal * 0.08;
    let base = vec3<i32>(floor(coordinate));
    let f = fract(coordinate);
    let axes = select(vec3<u32>(0, 2, 4), vec3<u32>(1, 3, 5), normal < vec3<f32>(0.0));
    let lobe = normal * normal;
    var total = vec4<f32>(0.0);
    for (var i = 0u; i < 8u; i++) {
        let corner = vec3<i32>(vec3<u32>(i & 1u, (i >> 1u) & 1u, i >> 2u));
        let cell = base + corner;
        let at = probe_index(cell, level);
        let tag = field.probes[at].address;
        if tag.w == 0 || any(tag.xyz != cell) { continue; }
        let age = (i32(bounce.sampling.z) + 12289 - tag.w) % 12288;
        if age >= 12 { continue; }
        let offset = coordinate - vec3<f32>(cell);
        let distance_to_probe = max(length(offset), 0.0001);
        let facing = clamp(0.5 - 0.5 * dot(normal, offset) / distance_to_probe, 0.0, 1.0);
        let octants = select(vec3<u32>(0), vec3<u32>(1, 2, 4), offset >= vec3<f32>(0.0));
        let m = field.probes[at].distance[octants.x + octants.y + octants.z];
        let beyond = max(distance_to_probe - m.x, 0.0);
        let variance = max(m.y - m.x * m.x, 0.0001);
        let visible = variance / (variance + beyond * beyond);
        let blend = select(1.0 - f, f, corner != vec3<i32>(0));
        let weight = blend.x * blend.y * blend.z * facing * facing * visible * visible * visible;
        let light = field.probes[at].irradiance[axes.x] * lobe.x
                  + field.probes[at].irradiance[axes.y] * lobe.y
                  + field.probes[at].irradiance[axes.z] * lobe.z;
        total += light * weight;
    }
    return mix(fallback, total.rgb / max(total.a, 0.00001), smoothstep(0.0, 0.005, total.a));
}

// Widely spaced probes see open sky through small gaps in a canopy. Estimate how much of that
// skylight is blocked by nearby leaf cards, retaining the local sun and lamp contribution.
fn canopy_cover(pixel: vec2<i32>, distance_here: f32) -> f32 {
    let steps = array<vec2<i32>, 8>(vec2(3, 0), vec2(-3, 0), vec2(0, 3), vec2(0, -3),
        vec2(5, 5), vec2(-5, 5), vec2(5, -5), vec2(-5, -5));
    var coverage = 0.0;
    for (var i = 0; i < 8; i++) {
        let q = clamp(pixel + steps[i], vec2<i32>(0), vec2<i32>(bounce.size.xy) - 1);
        let d = textureLoad(depth, q, 0);
        if d <= 0.0 || abs(textureLoad(normals, q, 0).a) != 2.0 { continue; }
        coverage += 1.0 - smoothstep(1.0, 6.0, abs(bounce.view.x / d - distance_here));
    }
    return coverage * 0.125;
}

@compute @workgroup_size(8, 8)
fn read_grid(@builtin(global_invocation_id) id: vec3<u32>) {
    let cell = vec2<i32>(id.xy);
    if any(cell >= vec2<i32>(bounce.size.zw)) { return; }
    let pixel = cell_pixel(cell);
    let d = textureLoad(depth, pixel, 0);
    let encoded = textureLoad(normals, pixel, 0);
    if d <= 0.0 || encoded.a == 0.0 || field.ready == 0u {
        textureStore(out_light, cell, vec4<f32>(0.0));
        textureStore(out_surface, cell, vec4<f32>(0.0));
        return;
    }
    let normal = normalize(encoded.xyz * 2.0 - 1.0);
    let world = at_depth(bounce.clip_to_world, pixel_uv(pixel), d);
    let away = abs(world - bounce.camera.xyz);
    let radius = max(max(away.x, away.y), 2.0 * away.z);
    let level = select(select(0u, 1u, radius >= 10.0), 2u, radius >= 30.0);
    let edge = smoothstep(8.0, 10.0, radius / STRIDE[level]);
    let ambient = open_light(normal);
    var amount = ambient;
    if edge < 1.0 { amount = probe_light(world, normal, level, ambient); }
    if edge > 0.0 {
        var outer = ambient;
        if level < 2u { outer = probe_light(world, normal, level + 1u, ambient); }
        amount = mix(amount, outer, edge);
    }
    if abs(encoded.a) == 2.0 && radius < 90.0 {
        let cover = canopy_cover(pixel, bounce.view.x / d) * (1.0 - smoothstep(72.0, 90.0, radius));
        let sky = surroundings(1.0);
        amount -= cover * min(0.3 * sky, max(amount - 0.5 * ambient, vec3<f32>(0.0)));
    }
    textureStore(out_light, cell, vec4<f32>(amount, 1.0));
    textureStore(out_surface, cell, vec4<f32>(bounce.view.x / d, encode_normal(normal), abs(encoded.a)));
}
