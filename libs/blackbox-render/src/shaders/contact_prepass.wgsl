// `bias.x`: the colour pass's texture LOD bias. Cutouts the colour pass samples with that bias take it too, so
// with a shared depth buffer the prepass never keeps a fragment the colour pass discards.
// `bias.yzw` is the camera position and `layers.x` the switches of the surface layers, for the surface colour.
struct Camera { matrix: mat4x4<f32>, bias: vec4<f32>, layers: vec4<f32> };
@group(0) @binding(0) var<uniform> camera: Camera;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var image_sampler: sampler;
struct In {
    @location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) color: vec4<f32>, @location(3) uv: vec2<f32>,
};
// instance input: begin
// The per-instance model matrix, one column per attribute. A renderer with an instance store replaces this block
// (see `instance_view.rs`): the instance then carries a slot at location 4 and the matrix is read from the store.
struct InstanceIn {
    @location(4) model_0: vec4<f32>, @location(5) model_1: vec4<f32>,
    @location(6) model_2: vec4<f32>, @location(7) model_3: vec4<f32>,
    @location(12) shadow_flags: vec4<f32>,
};
fn instance_model(i: InstanceIn) -> mat4x4<f32> { return mat4x4<f32>(i.model_0, i.model_1, i.model_2, i.model_3); }
fn instance_receives_shadow(i: InstanceIn) -> u32 { return u32(i.shadow_flags.x); }
// instance input: end
struct Out { @invariant @builtin(position) clip: vec4<f32>, @location(0) normal: vec3<f32>, @location(1) uv: vec2<f32>, @location(2) alpha: f32, @location(3) world: vec3<f32>, };
@vertex fn vs_main(v: In, placed: InstanceIn) -> Out {
    var out: Out;
    let model = instance_model(placed);
    let world = model * vec4<f32>(v.position, 1.0);
    out.clip = camera.matrix * world;
    out.world = world.xyz;
    out.normal = cross(model[1].xyz, model[2].xyz) * v.normal.x + cross(model[2].xyz, model[0].xyz) * v.normal.y + cross(model[0].xyz, model[1].xyz) * v.normal.z;
    out.uv = v.uv; out.alpha = v.color.a;
    return out;
}
const MIN_NORMAL_LENGTH = 0.001;
fn encoded(n: vec3<f32>) -> vec4<f32> {
    if length(n) < MIN_NORMAL_LENGTH { return vec4<f32>(0.0); }
    return vec4<f32>(normalize(n) * 0.5 + 0.5, 1.0);
}
// surface output: begin
// What a surface writes. While DLSS Ray Reconstruction runs, `surface_material.wgsl` replaces this block and adds a
// second target.
struct Surface { @location(0) normal: vec4<f32> };
fn surface(normal: vec4<f32>, uv: vec2<f32>, world: vec3<f32>) -> Surface { return Surface(normal); }
// surface output: end
@fragment fn fs_opaque(in: Out) -> Surface { return surface(encoded(in.normal), in.uv, in.world); }
fn biased(uv: vec2<f32>) -> f32 { return textureSampleBias(image, image_sampler, uv, camera.bias.x).a; }
@fragment fn fs_cutout(in: Out) -> Surface {
    if biased(in.uv) * in.alpha < 0.5 { discard; }
    return surface(encoded(in.normal), in.uv, in.world);
}
@fragment fn fs_glossy_cutout(in: Out) -> Surface {
    // Match the glossy colour shader: vertex alpha is not the texture-alpha cutoff, and it takes no LOD bias.
    if textureSample(image, image_sampler, in.uv).a < 0.5 { discard; }
    return surface(encoded(in.normal), in.uv, in.world);
}
@fragment fn fs_window_cutout(in: Out) -> Surface {
    // Original windows cut on texture alpha alone, like glossy cutouts, but sample with the LOD bias.
    if biased(in.uv) < 0.5 { discard; }
    return surface(encoded(in.normal), in.uv, in.world);
}

@fragment fn fs_tree_cutout(in: Out) -> Surface {
    // Leaf lighting normals are deliberately bent away from their card planes.
    // AO/contact rays need the visible geometric plane; evaluate before discard.
    let plane = -cross(dpdx(in.world), dpdy(in.world));
    if biased(in.uv) < 0.5 { discard; }
    // The alpha test for a usable normal (>= 0.5) stays the same for AO, shadows and reconstruction.
    // Bounce recognises tree cards by magnitude 2. A small footprint keeps its direction and its
    // unoccluded ambient estimate, so the crown can combine it with nearby traced samples.
    let area = length(plane);
    let kind = select(-2.0, 2.0, area >= MIN_NORMAL_LENGTH);
    let card = vec4<f32>(plane * (0.5 / max(area, 1e-12)) + 0.5, kind);
    return surface(select(vec4<f32>(0.0), card, area > 1e-12), in.uv, in.world);
}

@fragment fn fs_prelit_cutout(in: Out) -> Surface {
    if 2.0 * biased(in.uv) * in.alpha <= 0.375 { discard; }
    return surface(encoded(in.normal), in.uv, in.world);
}

@fragment fn fs_world_cutout(in: Out) -> Surface {
    if biased(in.uv) * in.alpha <= 0.375 { discard; }
    return surface(encoded(in.normal), in.uv, in.world);
}
