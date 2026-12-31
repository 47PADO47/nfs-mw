// Shared by the passes of the bounce light (`gpu/bounce/mod.rs`): parameters and the half-resolution surface.
struct Bounce {
    clip_to_world: mat4x4<f32>,
    // Last frame's clip space without its jitter, to world.
    previous_to_world: mat4x4<f32>,
    // Camera position; ray length.
    camera: vec4<f32>,
    // Towards the sun; ray bias.
    sun: vec4<f32>,
    // Ambient and direct colour of the frame in the display domain; strength, darkest share.
    ambient: vec4<f32>,
    direct: vec4<f32>,
    // Dimming of the world's own light at night; gain on reflected sun and lamp light.
    night: vec4<f32>,
    // Full size, half size.
    size: vec4<f32>,
    // Near plane, last frame's near plane, world size of a pixel at one metre, history usable (1).
    view: vec4<f32>,
    // Jitter change in uv; frame number; rays per pixel.
    sampling: vec4<f32>,
    // Surfaces light is followed over; painted shade kept (1); paths per cell; light cache read (1), written (2),
    // ray lengths (4), directional sky on miss (8).
    path: vec4<u32>,
    // Directional enhanced sky for miss rays (`gpu/bounce/sky.rs`): sun direction + celestial flag, fog sRGB + ground
    // fog, cloud coverage / sunset warmth / sky brightness / night amount, active / cloud_map ready / fog glow / the factor holds the sky.
    sky_sun: vec4<f32>,
    sky_fog: vec4<f32>,
    sky_params: vec4<f32>,
    sky_flags: vec4<f32>,
};
@group(0) @binding(0) var<uniform> bounce: Bounce;

// The full-resolution pixel that stands for half-resolution cell `c`.
fn cell_pixel(c: vec2<i32>) -> vec2<i32> { return min(c * 2 + 1, vec2<i32>(bounce.size.xy) - 1); }

fn at_depth(inverse: mat4x4<f32>, uv: vec2<f32>, d: f32) -> vec3<f32> {
    let p = inverse * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
    return p.xyz / p.w;
}
fn pixel_uv(pixel: vec2<i32>) -> vec2<f32> { return (vec2<f32>(pixel) + 0.5) / bounce.size.xy; }

fn nonzero_sign(v: vec2<f32>) -> vec2<f32> { return select(vec2<f32>(-1.0), vec2<f32>(1.0), v >= vec2<f32>(0.0)); }
fn encode_normal(n: vec3<f32>) -> vec2<f32> {
    let v = n / (abs(n.x) + abs(n.y) + abs(n.z));
    return select((1.0 - abs(v.yx)) * nonzero_sign(v.xy), v.xy, v.z >= 0.0);
}
fn decode_normal(e: vec2<f32>) -> vec3<f32> {
    let z = 1.0 - abs(e.x) - abs(e.y);
    return normalize(vec3<f32>(select(e, (1.0 - abs(e.yx)) * nonzero_sign(e), z < 0.0), z));
}

// The display domain of the art to light amounts and back. A plain power keeps ratios independent of the level.
fn to_light(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3<f32>(0.0)), vec3<f32>(2.2)); }
fn to_display(c: vec3<f32>) -> vec3<f32> { return pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2)); }
