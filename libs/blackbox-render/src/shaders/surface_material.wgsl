// The surface output of `contact_prepass.wgsl` with the texture colour and the roughness of the material class, which
// DLSS Ray Reconstruction uses to tell texture detail from noise. Variation in place and decals are part of the colour
// (`surface_layers.wgsl`); the older texture variation is not.
override roughness: f32 = 1.0;
@group(1) @binding(5) var<uniform> texture_scroll: vec4<f32>;
struct Surface { @location(0) normal: vec4<f32>, @location(1) material: vec4<f32> };
fn tile_varies(code: f32) -> bool { return false; }
fn layer_switches() -> f32 { return camera.layers.x; }
fn surface(normal: vec4<f32>, uv: vec2<f32>, world: vec3<f32>) -> Surface {
    let layers = min(texture_scroll.w, 0.0);
    if layer_varies(texture_scroll.z, layers) || takes_decals(layers) {
        let colour = layered_diffuse(image, image_sampler, uv, world, camera.bias.yzw, camera.bias.x, texture_scroll.z, layers);
        return Surface(normal, vec4<f32>(colour.rgb, roughness));
    }
    return Surface(normal, vec4<f32>(textureSampleBias(image, image_sampler, uv, camera.bias.x).rgb, roughness));
}
