// Independent implementation of GGX importance sampling; theory: docs/specs/custom-paint-response.md.
@group(0) @binding(0) var source: texture_cube<f32>;
@group(0) @binding(1) var source_sampler: sampler;
@group(0) @binding(2) var output: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(3) var<uniform> kernel: array<vec4<f32>, 65>;
@group(0) @binding(4) var linear_source: texture_cube<f32>;

fn face_direction(face: u32, uv: vec2<f32>) -> vec3<f32> {
    let p = uv * 2.0 - 1.0;
    switch face {
        case 0u: { return normalize(vec3<f32>(1.0, -p.y, -p.x)); }
        case 1u: { return normalize(vec3<f32>(-1.0, -p.y, p.x)); }
        case 2u: { return normalize(vec3<f32>(p.x, 1.0, p.y)); }
        case 3u: { return normalize(vec3<f32>(p.x, -1.0, -p.y)); }
        case 4u: { return normalize(vec3<f32>(p.x, -p.y, 1.0)); }
        default: { return normalize(vec3<f32>(-p.x, -p.y, -1.0)); }
    }
}

@compute @workgroup_size(8, 8, 1)
fn prefilter_main(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = u32(kernel[0].x);
    if id.x >= size || id.y >= size { return; }
    let n = face_direction(id.z, (vec2<f32>(id.xy) + 0.5) / kernel[0].x);
    var up = vec3<f32>(0.0, 0.0, 1.0);
    if abs(n.z) > 0.99 { up = vec3<f32>(1.0, 0.0, 0.0); }
    let tangent = normalize(cross(up, n));
    let bitangent = cross(n, tangent);
    // The Rust kernel contains the same GGX distribution for both colour spaces.
    // Share directions without ever averaging encoded values into the linear cube.
    var encoded = vec3(0.0);
    var linear = vec3(0.0);
    var weight = 0.0;
    for (var i = 1u; i <= u32(kernel[0].y); i++) {
        let tap = kernel[i];
        let l = tangent * tap.x + bitangent * tap.y + n * tap.z;
        encoded += textureSampleLevel(source, source_sampler, l, tap.w).rgb * tap.z;
        linear += textureSampleLevel(linear_source, source_sampler, l, tap.w).rgb * tap.z;
        weight += tap.z;
    }
    textureStore(output, vec2<i32>(id.xy), i32(id.z), vec4(encoded / weight, 1.0));
    textureStore(output, vec2<i32>(id.xy), i32(id.z + 6u), vec4(linear / weight, 1.0));
}
