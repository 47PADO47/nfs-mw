// Shared night-time lighting helpers for path tracing (`bounce_trace.wgsl`) and reflection hits (`ray_paths.wgsl`):
// hardware ray-traced shadows for all 256 local lamps/headlights, architectural window night emission matching
// `window.wgsl`, and emissive vehicle lamps matching `glossy.wgsl`.
// Callers provide `rt_lamp_occluded(origin, ray, max_t) -> bool`.

fn rt_srgb_to_linear(c: vec3<f32>) -> vec3<f32> {
    let v = max(c, vec3<f32>(0.0));
    return select(pow((v + 0.055) / 1.055, vec3<f32>(2.4)), v / 12.92, v <= vec3<f32>(0.04045));
}

fn rt_linear_to_srgb(c: vec3<f32>) -> vec3<f32> {
    let v = max(c, vec3<f32>(0.0));
    return select(1.055 * pow(v, vec3<f32>(1.0 / 2.4)) - 0.055, 12.92 * v, v <= vec3<f32>(0.0031308));
}

fn rt_local_casts_shadow(index: u32) -> bool {
    return (shadow_data.local_shadow_mask[index / 128u][(index % 128u) / 32u] & (1u << (index % 32u))) != 0u;
}

// Shadow rays one surface point may trace. They go to the shadow-casting lamps that would light it most; the others
// take their shadow map where they have one and are unshadowed otherwise. Without this a point under many lamps would
// trace up to 256 rays.
const RT_MAX_LAMP_RAYS = 16u;

// What lamp `i` brings to `origin` with shading normal `n` when nothing is in the way, and its shadow ray.
struct RtLamp { light: vec3<f32>, direction: vec3<f32>, ray: f32 };

fn rt_lamp(i: u32, origin: vec3<f32>, n: vec3<f32>) -> RtLamp {
    let none = RtLamp(vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
    let light = shadow_data.local_positions[i];
    let delta = light.xyz - origin;
    let distance2 = dot(delta, delta);
    if distance2 <= 0.000001 || distance2 >= light.w * light.w { return none; }
    let d = sqrt(distance2);
    let l = delta / d;
    let lambert = max(dot(n, l), 0.0);
    if lambert <= 0.0 { return none; }
    let facing = dot(-l, shadow_data.local_directions[i].xyz);
    var cone = smoothstep(shadow_data.local_directions[i].w, shadow_data.local_colors[i].w, facing);
    let beam_mode = shadow_data.local_uppers[i].w;
    // A tail lamp lights a pool instead of a cone (`local_lights.wgsl`).
    if beam_mode < -0.5 { cone = rear_pool(facing * d, distance2, delta.z); }
    if cone <= 0.0 { return none; }
    var spill = 0.0;
    if beam_mode == 2.0 || beam_mode == 4.0 {
        let height = dot(-l, shadow_data.local_uppers[i].xyz);
        let near_wall = (1.0 - smoothstep(5.0, 18.0, d)) * (1.0 - smoothstep(0.35, 0.8, abs(n.z)));
        spill = 0.19 * cone * near_wall * (1.0 - smoothstep(0.30, 1.65, height));
    }
    if beam_mode > 0.5 {
        cone *= cutoff_gain(-l, shadow_data.local_directions[i].xyz, shadow_data.local_uppers[i]);
    }
    let diffuse_cone = max(cone, spill);
    if diffuse_cone <= 0.0 { return none; }
    let reach = max(1.0 - distance2 / (light.w * light.w), 0.0);
    let falloff = reach * reach / (1.0 + 0.04 * distance2);
    var diffuse = shadow_data.local_colors[i].rgb * (falloff * lambert * diffuse_cone);
    if beam_mode > 2.5 {
        let focus = smoothstep(0.915, 0.998, facing) * smoothstep(3.0, 15.0, d);
        let core = focus * reach * reach / (1.0 + 0.0016 * distance2);
        let receiver = lambert / (1.0 + 4.0 * lambert);
        diffuse += shadow_data.local_colors[i].rgb * (1.55 * receiver * cone * core);
    }
    // Stop short of the lamp housing (street fixture globe/pole or headlight bezel).
    let end_margin = select(0.65, 0.22, beam_mode > 0.5);
    return RtLamp(diffuse, l, d - end_margin);
}

// How much of a lamp that gets no ray arrives: its shadow map's answer, or all of it without one.
fn rt_lamp_mapped(i: u32, origin: vec3<f32>) -> f32 {
    if i >= u32(shadow_data.local_options.y) || shadow_data.local_weights[i / 4u][i % 4u] <= 0.0 { return 1.0; }
    let projected = shadow_data.local_matrices[i] * vec4<f32>(origin, 1.0);
    let p = projected.xyz / max(projected.w, 1e-6);
    let uv = p.xy * vec2<f32>(0.5, -0.5) + 0.5;
    let outside = projected.w <= 0.0 || p.z < 0.0 || p.z > 1.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0));
    if outside { return 0.0; }
    return mix(1.0, local_shadow_visibility(uv, p.z - 0.00003, i), shadow_data.local_weights[i / 4u][i % 4u]);
}

// Diffuse contribution of all local lamps and headlights reaching `origin` (already offset off the surface plane)
// with shading normal `normal`. When the TLAS is complete, up to `RT_MAX_LAMP_RAYS` shadow-casting lamps trace a
// hardware shadow ray, so lamps past the 64 shadow maps do not leak through walls and overpasses.
fn rt_local_lighting(origin: vec3<f32>, normal: vec3<f32>) -> vec3<f32> {
    if shadow_data.local_options.x < 0.5 { return vec3<f32>(0.0); }
    let n = normal / max(length(normal), 0.0001);
    let complete = rt_control.scene.y != 0u;
    var diffuse = vec3<f32>(0.0);
    var under = vec3<f32>(0.0);
    // The lamps that get a ray so far, and how bright each is here.
    var traced: array<u32, RT_MAX_LAMP_RAYS>;
    var brightness: array<f32, RT_MAX_LAMP_RAYS>;
    var rays = 0u;
    let buckets = local_light_buckets();
    for (var bucket = 0u; bucket < buckets; bucket++) {
        var mask = local_light_mask(origin, bucket);
        loop {
            if mask == 0u { break; }
            let bit = firstTrailingBit(mask);
            mask &= mask - 1u;
            let i = bucket * 32u + bit;
            if i >= u32(shadow_data.local_options.x) { continue; }
            // The light under a car is one soft shape without a lamp to aim a ray at (`underbody.wgsl`).
            if shadow_data.local_uppers[i].w < -1.5 {
                let away = shadow_data.local_positions[i].xyz - origin;
                if dot(away, away) < shadow_data.local_positions[i].w * shadow_data.local_positions[i].w {
                    under += underbody_light(i, origin, n, n, n, vec2<f32>(0.0), false).pool;
                }
                continue;
            }
            let lamp = rt_lamp(i, origin, n);
            let luma = dot(lamp.light, vec3<f32>(0.2126, 0.7152, 0.0722));
            if luma <= 0.0 { continue; }
            var unranked = i;
            var light = lamp.light;
            if complete && rt_local_casts_shadow(i) && lamp.ray > 0.05 {
                if rays < RT_MAX_LAMP_RAYS {
                    traced[rays] = i;
                    brightness[rays] = luma;
                    rays++;
                    continue;
                }
                var dimmest = 0u;
                for (var k = 1u; k < RT_MAX_LAMP_RAYS; k++) {
                    if brightness[k] < brightness[dimmest] { dimmest = k; }
                }
                if luma > brightness[dimmest] {
                    unranked = traced[dimmest];
                    light = rt_lamp(unranked, origin, n).light;
                    traced[dimmest] = i;
                    brightness[dimmest] = luma;
                }
            }
            diffuse += light * rt_lamp_mapped(unranked, origin);
        }
    }
    for (var k = 0u; k < rays; k++) {
        let lamp = rt_lamp(traced[k], origin, n);
        if !rt_lamp_occluded(origin, lamp.direction, lamp.ray) { diffuse += lamp.light; }
    }
    return diffuse / (vec3<f32>(1.0) + diffuse * 0.65) + 0.7 * under;
}

// Night interior glow of architectural glass (`window.wgsl`), recovering the exact UV-plane room origin analytically
// from the hit triangle so the same rooms light up on screen, in reflections and in bounced light.
fn rt_window_emission(
    wp0: vec3<f32>,
    wp1: vec3<f32>,
    wp2: vec3<f32>,
    uv0: vec2<f32>,
    uv1: vec2<f32>,
    uv2: vec2<f32>,
    uv: vec2<f32>,
    tex: vec4<f32>,
    night: f32,
    enhanced: bool,
) -> vec3<f32> {
    if !enhanced || night <= 0.0 { return vec3<f32>(0.0); }
    let e1 = wp1 - wp0;
    let e2 = wp2 - wp0;
    let d1 = uv1 - uv0;
    let d2 = uv2 - uv0;
    let det = d1.x * d2.y - d1.y * d2.x;
    if abs(det) <= 1e-10 { return vec3<f32>(0.0); }
    let du = (e1 * d2.y - e2 * d1.y) / det;
    let dv = (e2 * d1.x - e1 * d2.x) / det;
    let origin = wp0 - du * uv0.x - dv * uv0.y;
    return room_glow(room_light(origin, uv), tex, night);
}

// The light of a lit car lens (`glossy.wgsl`: Emissive = 12, EmissiveRed = 13, RunningRed = 14), linear: the car itself
// is drawn with the same.
fn rt_car_lamp(kind: u32, tex: vec3<f32>, night: f32) -> vec3<f32> {
    let source = rt_srgb_to_linear(tex);
    let strength = smoothstep(0.22, 0.7, max(source.r, max(source.g, source.b)));
    if kind == 12u { return source * strength * mix(0.6, 1.25, night); }
    let day = strength * smoothstep(0.04, 0.30, tex.r - tex.g);
    let lens = smoothstep(0.04, 0.30, tex.r - max(tex.g, tex.b)) * smoothstep(0.09, 0.59, source.r);
    return vec3<f32>(1.0, 0.015, 0.005) * source.r * mix(day, lens, night) * mix(0.4, select(0.94, 0.42, kind == 14u), night);
}

// The same in display space, nothing for the other surfaces.
fn rt_glossy_emission(surface_w: f32, tex: vec3<f32>, night: f32) -> vec3<f32> {
    if surface_w <= 11.5 || surface_w > 14.5 { return vec3<f32>(0.0); }
    return rt_linear_to_srgb(rt_car_lamp(u32(surface_w + 0.1), tex, night));
}
