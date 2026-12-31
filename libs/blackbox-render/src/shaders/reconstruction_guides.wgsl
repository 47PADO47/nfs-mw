// The guide images of DLSS Ray Reconstruction from the surface prepass.
struct Params { clip_to_world: mat4x4<f32>, camera: vec4<f32> };
@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var normals: texture_2d<f32>;
@group(0) @binding(3) var material: texture_2d<f32>;
@group(0) @binding(4) var out_normals: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var out_diffuse: texture_storage_2d<rgba8unorm, write>;
@group(0) @binding(6) var out_specular: texture_storage_2d<rgba8unorm, write>;
// What the reflection rays found (`ray_guide.wgsl`); a single empty pixel without them.
@group(0) @binding(7) var mirror: texture_2d<f32>;
@group(0) @binding(8) var out_distance: texture_storage_2d<r32float, write>;

// Reflectance of a dielectric seen head-on.
const HEAD_ON: f32 = 0.04;

// Share of the surroundings a surface reflects: the split-sum environment term in its common analytic fit
// (B. Karis, "Physically Based Shading on Mobile").
fn environment_share(roughness: f32, facing: f32) -> f32 {
    let r = roughness * vec4<f32>(-1.0, -0.0275, -0.572, 0.022) + vec4<f32>(1.0, 0.0425, 1.04, -0.04);
    let a = min(r.x * r.x, exp2(-9.28 * facing)) * r.x + r.y;
    return clamp(HEAD_ON * (-1.04 * a + r.z) + 1.04 * a + r.w, 0.0, 1.0);
}

@compute @workgroup_size(8, 8)
fn guides(@builtin(global_invocation_id) id: vec3<u32>) {
    let size = textureDimensions(depth);
    if any(id.xy >= size) { return; }
    let pixel = vec2<i32>(id.xy);
    let encoded = textureLoad(normals, pixel, 0);
    let d = textureLoad(depth, pixel, 0);
    // Sky, and draws the prepass leaves out: the values the SDK documents for pixels without a surface.
    if encoded.a < 0.5 || d <= 0.0 {
        textureStore(out_normals, pixel, vec4<f32>(0.0));
        textureStore(out_diffuse, pixel, vec4<f32>(0.5, 0.5, 0.5, 1.0));
        textureStore(out_specular, pixel, vec4<f32>(0.0));
        textureStore(out_distance, pixel, vec4<f32>(0.0));
        return;
    }
    var surface = textureLoad(material, pixel, 0);
    var traced = vec4<f32>(0.0);
    if all(textureDimensions(mirror) == size) { traced = textureLoad(mirror, pixel, 0); }
    // The prepass knows the dry road only.
    if traced.w > 0.0 && traced.y >= 0.0 { surface.a = traced.y; }
    let normal = normalize(encoded.xyz * 2.0 - 1.0);
    let uv = (vec2<f32>(id.xy) + 0.5) / vec2<f32>(size);
    let world = params.clip_to_world * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    let view = normalize(params.camera.xyz - world.xyz / world.w);
    // Foliage and other thin surfaces show their back too.
    let share = environment_share(surface.a, abs(dot(normal, view)));
    textureStore(out_normals, pixel, vec4<f32>(normal, surface.a));
    textureStore(out_diffuse, pixel, vec4<f32>(surface.rgb, 1.0));
    textureStore(out_specular, pixel, vec4<f32>(vec3<f32>(share), 1.0));
    textureStore(out_distance, pixel, vec4<f32>(traced.x, 0.0, 0.0, 0.0));
}
