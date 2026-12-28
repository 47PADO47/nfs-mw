// Render the nearest surface of an entire model with uniform coverage.
// The scene may be at a different resolution and has already been resolved.
struct View {
    clip: mat4x4<f32>,
    eye_alpha: vec4<f32>,
    scale: vec4<f32>,
}
@group(0) @binding(0) var<uniform> view: View;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(1) @binding(0) var image: texture_2d<f32>;
@group(1) @binding(1) var filtering: sampler;

struct Surface {
    @builtin(position) @invariant position: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) eye: vec3<f32>,
    @location(2) tint: vec4<f32>,
    @location(3) uv: vec2<f32>,
}

@vertex
fn vertex(@location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
          @location(2) color: vec4<f32>, @location(3) uv: vec2<f32>,
          @location(4) a: vec4<f32>, @location(5) b: vec4<f32>,
          @location(6) c: vec4<f32>, @location(7) d: vec4<f32>,
          @location(8) tint: vec4<f32>) -> Surface {
    let model = mat4x4<f32>(a,b,c,d);
    let world = model * vec4(position,1.0);
    return Surface(view.clip * world, (model * vec4(normal,0.0)).xyz,
                   view.eye_alpha.xyz - world.xyz, vec4(tint.rgb * color.bgr, tint.a), uv);
}

@fragment
fn surface(s: Surface) -> @location(0) vec4<f32> {
    let texel = textureSample(image, filtering, s.uv);
    let pixel = vec2<i32>(s.position.xy * view.scale.xy);
    if s.position.z < textureLoad(depth, pixel, 0) || texel.a < s.tint.a { discard; }
    let n = normalize(s.normal);
    let rim = pow(1.0 - clamp(abs(dot(n, normalize(s.eye))), 0.0, 1.0), 3.0);
    let base = texel.rgb * s.tint.rgb * (0.83 + 0.33 * n.z);
    let glow = vec3(0.10, 0.70, 0.94);
    let rgb = mix(base, glow, 0.22) + rim * vec3(0.40, 0.70, 0.78);
    return vec4(rgb, view.eye_alpha.a * (0.72 + 0.28 * rim));
}
