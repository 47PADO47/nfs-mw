enable wgpu_ray_query, wgpu_binding_array;
// Light that reaches a surface from its surroundings: one ray per half-resolution pixel and frame, spread over the
// hemisphere by the cosine. A ray that hits a surface brings the light the surface shows on screen (sun with a shadow
// ray, ambient, lamps), one that leaves the scene brings the sky.
// `colour`: RGBA8. `normal`: octahedral. `surface`: 1 + normal map layer (0: none), shadow mode in the top four bits.
struct RtVertex { position: vec3<f32>, colour: u32, uv: vec2<f32>, normal: u32, surface: u32 };
struct RtMaterial {
    diffuse_min: vec4<f32>, diffuse_range: vec4<f32>, specular_min: vec4<f32>,
    specular_range: vec4<f32>, params: vec4<f32>, surface: vec4<f32>, live: vec4<f32>
};
struct RtControl { scene: vec4<u32>, tuning: vec4<f32>, bounce: vec4<f32> };
@group(1) @binding(1) var rt_scene: acceleration_structure;
@group(1) @binding(2) var<storage, read> rt_vertices: array<RtVertex>;
@group(1) @binding(3) var<storage, read> rt_triangles: array<vec4<u32>>;
@group(1) @binding(4) var rt_textures: texture_2d_array<f32>;
@group(1) @binding(5) var rt_sampler: sampler;
@group(3) @binding(1) var<uniform> rt_control: RtControl;
@group(1) @binding(6) var<storage, read> rt_instance: array<vec2<u32>>;
@group(1) @binding(7) var<storage, read> rt_materials: array<RtMaterial>;
// The textures near the camera, read at full detail; `rt_control.scene.z` is the finest side in pixels a ray may read.
@group(1) @binding(0) var rt_detail_textures: binding_array<texture_2d<f32>>;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var out_light: texture_storage_2d<rgba16float, write>;
@group(0) @binding(4) var out_surface: texture_storage_2d<rgba16float, write>;
// Per-frame normalisation scale written by `compute_sky_scale` (`bounce_sky_mean.wgsl`).
@group(0) @binding(8) var<storage, read> sky_scale: vec4<f32>;

// Whether light is followed over more than one surface (`bounce.path.x`): a pipeline is made for one or the other.
override PATHS: bool = false;

// The light of open surroundings when a ray leaves the scene: rendered sky above (when enhanced sky is active),
// neutral sunlit ground below.
fn surroundings(ray: vec3<f32>) -> vec3<f32> {
    if ray.z < 0.0 { return open_ground(); }
    if bounce.sky_flags.x < 0.5 { return open_sky(); }
    return raw_sky(ray) * sky_scale.rgb;
}

// Reflection and shadow instances alike.
const EVERY_INSTANCE = 3u;
const FIRST_HIT = 4u;
const LEAF_LIGHT = 0.6;

fn hit_texture(layer: u32, uv: vec2<f32>, lod: f32) -> vec4<f32> {
    if (layer & 32768u) != 0u {
        let slot = layer & 32767u;
        let size = textureDimensions(rt_detail_textures[slot]);
        let side = f32(max(size.x, size.y));
        let level = max(lod + log2(side / 128.0), log2(side / f32(rt_control.scene.z)));
        return textureSampleLevel(rt_detail_textures[slot], rt_sampler, uv, max(level, 0.0));
    }
    return textureSampleLevel(rt_textures, rt_sampler, uv, i32(layer), lod);
}
fn hit_triangle(custom: u32, instance: u32, geometry: u32, primitive: u32) -> vec4<u32> {
    return rt_triangles[custom + primitive + select(0u, rt_instance[instance].x >> 1u, geometry != 0u)];
}
fn trace(origin: vec3<f32>, ray: vec3<f32>, reach: f32, flags: u32) -> RayIntersection {
    var query: ray_query;
    rayQueryInitialize(&query, rt_scene, RayDesc(flags, EVERY_INSTANCE, 0.01, reach, origin, ray));
    while rayQueryProceed(&query) {
        // Only cutouts get here: the opaque triangles commit by themselves.
        let hit = rayQueryGetCandidateIntersection(&query);
        let t = hit_triangle(hit.instance_custom_data, hit.instance_index, hit.geometry_index, hit.primitive_index);
        // Glass and glowing artwork (`ray_reflections/shadow.rs`).
        if rt_vertices[t.x].surface >> 28u >= 6u { continue; }
        let bary = vec3<f32>(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
        let uv = rt_vertices[t.x].uv * bary.x + rt_vertices[t.y].uv * bary.y + rt_vertices[t.z].uv * bary.z;
        if hit_texture(t.w & 65535u, uv, 1.0).a < 0.5 { continue; }
        rayQueryConfirmIntersection(&query);
    }
    return rayQueryGetCommittedIntersection(&query);
}

fn rt_lamp_occluded(origin: vec3<f32>, ray: vec3<f32>, max_t: f32) -> bool {
    return trace(origin, ray, max_t, FIRST_HIT).kind != 0u;
}

// How far the last ray that looked for a surface went.
var<private> ray_length: f32;

// The surface a ray came to, or the light it brings when there is none that reflects any.
struct Hit {
    ends: bool,
    light: vec3<f32>,
    distance: f32,
    // Off the surface, on the side the ray came from.
    point: vec3<f32>,
    normal: vec3<f32>,
    // Where a ray to the sun starts, and how much the surface faces it.
    lit_from: vec3<f32>,
    facing: f32,
    family: u32,
    texel: vec4<f32>,
    // The art's vertex colour; white on glossy surfaces, which have their own diffuse colour in `albedo`.
    shade: vec3<f32>,
    albedo: vec3<f32>,
    // Display-domain self-emission (lit signs/neon, night windows, vehicle headlamps/taillights).
    emission: vec3<f32>,
};
fn brings(light: vec3<f32>) -> Hit {
    var hit: Hit;
    hit.ends = true;
    hit.light = light;
    return hit;
}
fn find(origin: vec3<f32>, ray: vec3<f32>) -> Hit {
    let hit = trace(origin, ray, bounce.camera.w, 0u);
    ray_length = select(hit.t, bounce.camera.w, hit.kind == 0u);
    if hit.kind == 0u { return brings(surroundings(ray)); }
    let t = hit_triangle(hit.instance_custom_data, hit.instance_index, hit.geometry_index, hit.primitive_index);
    let a = rt_vertices[t.x];
    let b = rt_vertices[t.y];
    let c = rt_vertices[t.z];
    let bary = vec3<f32>(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
    let colour = (unpack4x8unorm(a.colour) * bary.x + unpack4x8unorm(b.colour) * bary.y
        + unpack4x8unorm(c.colour) * bary.z).rgb;
    let texel = hit_texture(t.w & 65535u, a.uv * bary.x + b.uv * bary.y + c.uv * bary.z, 3.0);
    let family = ((t.w >> 16u) & 255u) | ((t.w >> 26u) << 8u);
    // Artwork with its light painted in shows just that. To a single bounce windows are such artwork too.
    if family == 0u || (family == 4u && !PATHS) { return brings(to_light(2.0 * texel.rgb * colour * bounce.night.rgb)); }
    let plane = transpose(mat3x3<f32>(hit.world_to_object[0], hit.world_to_object[1], hit.world_to_object[2]))
        * cross(b.position - a.position, c.position - a.position);
    if dot(plane, plane) < 1e-24 { return brings(vec3<f32>(0.0)); }
    var normal = normalize(plane);
    normal = select(normal, -normal, dot(normal, ray) > 0.0);
    let towards = dot(normal, bounce.sun.xyz);
    // Leaves, the alpha-tested triangles, pass on part of the sun on their far side.
    let through = (t.w & (1u << 24u)) != 0u && towards < 0.0;
    var found: Hit;
    found.distance = hit.t;
    found.normal = normal;
    found.point = origin + ray * hit.t + normal * bounce.sun.w;
    found.lit_from = origin + ray * hit.t + select(normal, -normal, through) * bounce.sun.w;
    found.facing = towards * select(1.0, -LEAF_LIGHT, through);
    found.family = family;
    found.texel = texel;
    found.shade = colour;
    found.albedo = 2.0 * texel.rgb;
    found.emission = vec3<f32>(0.0);
    if family == 3u {
        found.emission = texel.rgb * texel.a * bitcast<f32>(rt_instance[hit.instance_index].y);
    } else if family == 4u {
        let wp0 = hit.object_to_world * vec4<f32>(a.position, 1.0);
        let wp1 = hit.object_to_world * vec4<f32>(b.position, 1.0);
        let wp2 = hit.object_to_world * vec4<f32>(c.position, 1.0);
        let night = saturate(shadow_data.local_options.w);
        let uv = a.uv * bary.x + b.uv * bary.y + c.uv * bary.z;
        found.emission = rt_window_emission(wp0, wp1, wp2, a.uv, b.uv, c.uv, uv, texel, night, (bounce.path.w & 16u) != 0u);
    } else if family >= 5u {
        let material = rt_materials[family - 5u];
        found.albedo = texel.rgb * max(material.diffuse_min.rgb + material.diffuse_range.rgb * 0.5, vec3<f32>(0.0));
        found.shade = vec3<f32>(1.0);
        if PATHS {
            found.emission = rt_glossy_emission(material.surface.w, texel.rgb, saturate(shadow_data.local_options.w));
        }
    }
    return found;
}
// The part of the sun's light a surface gets.
fn sun_share(hit: Hit) -> f32 {
    if hit.facing <= 0.0 || all(bounce.direct.rgb <= vec3<f32>(0.0)) { return 0.0; }
    return select(0.0, hit.facing, trace(hit.lit_from, bounce.sun.xyz, 300.0, FIRST_HIT).kind == 0u);
}

// The light a surface shows on screen, for a single bounce.
fn shown_light(hit: Hit) -> vec3<f32> {
    if hit.ends { return hit.light; }
    let direct = bounce.direct.rgb * sun_share(hit);
    let lamps = local_lighting(hit.lit_from, hit.normal);
    let shaded = min(hit.albedo * bounce.ambient.rgb * hit.shade * bounce.night.rgb, vec3<f32>(2.0));
    var shown = shaded + hit.albedo * direct * bounce.night.rgb + hit.texel.rgb * lamps;
    shown += hit.emission;
    return bright_side(shaded, min(shown, vec3<f32>(2.0)), 1.0);
}

// The same surface to a path (`diffuse_path.wgsl`), in amounts of light: what it glows with by itself
// (scaled by `bounce.night.w` like direct sun and lamps so neon, signs, windows and car lenses match single-bounce),
fn path_emission(hit: Hit) -> vec3<f32> {
    return to_light(min(hit.emission, vec3<f32>(2.0))) * bounce.night.w;
}
// how much it passes on (a vertex colour of a half changes nothing, and much of the art's shade is what paths find),
fn path_reflectance(hit: Hit) -> vec3<f32> {
    let painted = select(0.1, 0.45, bounce.path.y != 0u);
    let world = hit.texel.rgb * mix(vec3<f32>(1.0), 2.0 * hit.shade, painted);
    return min(to_light(select(world, hit.albedo, hit.family >= 5u)), vec3<f32>(0.95));
}
// and what sun and lamps give it. The art adds its lights up in the display domain, on top of the ambient light, and the
// sun meets a world texture at twice its value. The gain is the one that the light of open surroundings has too.
fn path_direct(hit: Hit) -> vec3<f32> {
    let ambient = bounce.ambient.rgb * bounce.night.rgb;
    let sun = bounce.direct.rgb * bounce.night.rgb * sun_share(hit) * select(2.0, 1.0, hit.family >= 5u);
    let lit = ambient + sun + rt_local_lighting(hit.lit_from, hit.normal);
    return (to_light(lit) - to_light(ambient)) * bounce.night.w;
}

fn hash(v: vec3<u32>) -> vec3<u32> { return cache_hash(v); }

@compute @workgroup_size(8, 8)
fn trace_bounce(@builtin(global_invocation_id) id: vec3<u32>) {
    let cell = vec2<i32>(id.xy);
    if any(cell >= vec2<i32>(bounce.size.zw)) { return; }
    let pixel = cell_pixel(cell);
    let d = textureLoad(depth, pixel, 0);
    let encoded = textureLoad(normals, pixel, 0);
    if d <= 0.0 || encoded.a == 0.0 {
        textureStore(out_light, cell, vec4<f32>(0.0));
        textureStore(out_surface, cell, vec4<f32>(0.0));
        return;
    }
    let normal = normalize(encoded.xyz * 2.0 - 1.0);
    let world = at_depth(bounce.clip_to_world, pixel_uv(pixel), d);
    let away = world - bounce.camera.xyz;
    let distance = length(away);
    textureStore(out_surface, cell, vec4<f32>(bounce.view.x / d, encode_normal(normal), abs(encoded.a)));
    if rt_control.scene.y == 0u {
        // Part of the scene is still loading: no gap in it may pass for open sky.
        let none = select(0.0, bounce.camera.w, (bounce.path.w & 4u) != 0u);
        textureStore(out_light, cell, vec4<f32>(open_light(normal), none));
        return;
    }
    // A small tree card (contact_prepass.wgsl) used to skip the trace and resolve straight to
    // neutral. Express that same estimate in light units for the spatial filter. It costs no ray.
    if encoded.a < 0.0 {
        textureStore(out_light, cell, vec4<f32>(open_light(normal), 1.0));
        return;
    }
    let origin = world + normal * (bounce.sun.w + distance * 0.0015) - away * 0.0005;
    let up = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(normal.z) > 0.9);
    let tangent = normalize(cross(up, normal));
    let bitangent = cross(normal, tangent);
    let count = u32(bounce.sampling.w);
    let seed = vec2<f32>(hash(vec3<u32>(id.xy, 7u)).xy >> vec2<u32>(8u)) / 16777216.0;
    var sum = vec3<f32>(0.0);
    var lengths = 0.0;
    for (var i = 0u; i < count; i++) {
        // The R2 sequence over the frames, shifted per pixel: each pixel fills its hemisphere evenly in time.
        let turn = f32((u32(bounce.sampling.z) * count + i) & 4095u);
        let r = fract(seed + turn * vec2<f32>(0.7548776662, 0.5698402910));
        let radius = sqrt(r.x);
        let angle = 6.28318531 * r.y;
        let ray = tangent * (radius * cos(angle)) + bitangent * (radius * sin(angle)) + normal * sqrt(max(1.0 - r.x, 0.0));
        if !PATHS {
            sum += shown_light(find(origin, normalize(ray)));
            lengths += ray_length;
            continue;
        }
        sum += path_light(origin, normalize(ray), vec3<u32>(id.xy, u32(bounce.sampling.z) * count + i));
        lengths += first_length;
    }
    // Alpha: a surface was traced, or for Ray Regeneration how far its rays went.
    let alpha = select(1.0, lengths / f32(count), (bounce.path.w & 4u) != 0u);
    textureStore(out_light, cell, vec4<f32>(sum / f32(count), alpha));
}
