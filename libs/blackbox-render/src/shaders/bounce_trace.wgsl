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
struct RtControl { scene: vec4<u32>, tuning: vec4<f32> };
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
        if rt_vertices[t.x].surface >> 28u == 6u { continue; }
        let bary = vec3<f32>(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
        let uv = rt_vertices[t.x].uv * bary.x + rt_vertices[t.y].uv * bary.y + rt_vertices[t.z].uv * bary.z;
        if hit_texture(t.w & 65535u, uv, 1.0).a < 0.5 { continue; }
        rayQueryConfirmIntersection(&query);
    }
    return rayQueryGetCommittedIntersection(&query);
}

// What a ray brings back, in light amounts.
fn gather(origin: vec3<f32>, ray: vec3<f32>) -> vec4<f32> {
    let hit = trace(origin, ray, bounce.camera.w, 0u);
    if hit.kind == 0u { return vec4<f32>(surroundings(ray.z), bounce.camera.w); }
    let t = hit_triangle(hit.instance_custom_data, hit.instance_index, hit.geometry_index, hit.primitive_index);
    let a = rt_vertices[t.x];
    let b = rt_vertices[t.y];
    let c = rt_vertices[t.z];
    let bary = vec3<f32>(1.0 - hit.barycentrics.x - hit.barycentrics.y, hit.barycentrics);
    let colour = (unpack4x8unorm(a.colour) * bary.x + unpack4x8unorm(b.colour) * bary.y
        + unpack4x8unorm(c.colour) * bary.z).rgb;
    let texel = hit_texture(t.w & 65535u, a.uv * bary.x + b.uv * bary.y + c.uv * bary.z, 3.0);
    let coded = ((t.w >> 16u) & 255u) | ((t.w >> 26u) << 8u);
    // World glazing (`RT_GLASS` in `ray_reflection.wgsl`) is artwork here.
    let family = select(coded, 0u, coded == 16383u);
    // Artwork with its light painted in shows just that.
    if family == 0u { return vec4<f32>(to_light(2.0 * texel.rgb * colour * bounce.night.rgb), hit.t); }
    let plane = transpose(mat3x3<f32>(hit.world_to_object[0], hit.world_to_object[1], hit.world_to_object[2]))
        * cross(b.position - a.position, c.position - a.position);
    var normal = normalize(plane);
    normal = select(normal, -normal, dot(normal, ray) > 0.0);
    var facing = dot(normal, bounce.sun.xyz);
    // Leaves, the alpha-tested triangles, pass on part of the sun on their far side.
    let through = (t.w & (1u << 24u)) != 0u && facing < 0.0;
    let position = origin + ray * hit.t + select(normal, -normal, through) * bounce.sun.w;
    facing *= select(1.0, -LEAF_LIGHT, through);
    var albedo = 2.0 * texel.rgb;
    var shade = colour;
    if family >= 4u {
        let material = rt_materials[family - 4u];
        albedo = texel.rgb * max(material.diffuse_min.rgb + material.diffuse_range.rgb * 0.5, vec3<f32>(0.0));
        shade = vec3<f32>(1.0);
    }
    var direct = vec3<f32>(0.0);
    if facing > 0.0 && any(bounce.direct.rgb > vec3<f32>(0.0)) {
        if trace(position, bounce.sun.xyz, 300.0, FIRST_HIT).kind == 0u { direct = bounce.direct.rgb * facing; }
    }
    let shaded = min(albedo * bounce.ambient.rgb * shade * bounce.night.rgb, vec3<f32>(2.0));
    var shown = shaded + albedo * direct * bounce.night.rgb + texel.rgb * local_lighting(position, normal);
    if family == 3u { shown += texel.rgb * texel.a * bitcast<f32>(rt_instance[hit.instance_index].y); }
    return vec4<f32>(bright_side(shaded, min(shown, vec3<f32>(2.0)), 1.0), hit.t);
}

fn hash(v: vec3<u32>) -> vec3<u32> {
    // A 3-in 3-out integer hash of the PCG family (Jarzynski and Olano, 2020).
    var p = v * 1664525u + 1013904223u;
    p.x += p.y * p.z; p.y += p.z * p.x; p.z += p.x * p.y;
    p ^= p >> vec3<u32>(16u);
    p.x += p.y * p.z; p.y += p.z * p.x; p.z += p.x * p.y;
    return p;
}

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
        textureStore(out_light, cell, vec4<f32>(open_light(normal), 0.0));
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
    for (var i = 0u; i < count; i++) {
        // The R2 sequence over the frames, shifted per pixel: each pixel fills its hemisphere evenly in time.
        let turn = f32((u32(bounce.sampling.z) * count + i) & 4095u);
        let r = fract(seed + turn * vec2<f32>(0.7548776662, 0.5698402910));
        let radius = sqrt(r.x);
        let angle = 6.28318531 * r.y;
        let ray = tangent * (radius * cos(angle)) + bitangent * (radius * sin(angle)) + normal * sqrt(max(1.0 - r.x, 0.0));
        sum += gather(origin, normalize(ray)).rgb;
    }
    textureStore(out_light, cell, vec4<f32>(sum / f32(count), 1.0));
}
