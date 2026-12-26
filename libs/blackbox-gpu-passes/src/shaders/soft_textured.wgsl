// Textured particles that fade where they meet the scene: `textured_color` and `textured_alpha_color` of effects.wgsl
// with the depth of soft_particles.wgsl. `detail` is the brightness and the fade distance in world units.
@group(2) @binding(0) var particle_texture: texture_2d<f32>;
@group(2) @binding(1) var particle_sampler: sampler;

struct SoftTexel {
    rgb: vec3<f32>,
    alpha: f32,
    fog: f32,
};
fn soft_texel(in: VsOut) -> SoftTexel {
    let texel = textureSample(particle_texture, particle_sampler, in.uv);
    let brightness = select(1.0, in.detail.x, in.detail.x > 0.0);
    let alpha = clamp(texel.a * in.color.a * brightness, 0.0, 1.0);
    let shown = intersection_over(in, max(in.detail.y, 0.001));
    return SoftTexel(texel.rgb * in.color.rgb * brightness, alpha * shown, far_fog(in));
}
fn soft_textured_color(in: VsOut) -> vec4<f32> {
    let texel = soft_texel(in);
    return vec4<f32>(texel.rgb * (1.0 - texel.fog), texel.alpha);
}
fn soft_textured_alpha_color(in: VsOut) -> vec4<f32> {
    let texel = soft_texel(in);
    return hazed(texel.rgb, texel.alpha, texel.fog);
}

@fragment
fn fs_soft_textured(in: VsOut) -> @location(0) vec4<f32> {
    return soft_textured_color(in);
}

@fragment
fn fs_soft_textured_srgb(in: VsOut) -> @location(0) vec4<f32> {
    let c = soft_textured_color(in);
    return vec4<f32>(linear_from_gamma(c.rgb), c.a);
}

@fragment
fn fs_soft_textured_alpha(in: VsOut) -> @location(0) vec4<f32> {
    return soft_textured_alpha_color(in);
}

@fragment
fn fs_soft_textured_alpha_srgb(in: VsOut) -> @location(0) vec4<f32> {
    let c = soft_textured_alpha_color(in);
    return vec4<f32>(linear_from_gamma(c.rgb), c.a);
}
