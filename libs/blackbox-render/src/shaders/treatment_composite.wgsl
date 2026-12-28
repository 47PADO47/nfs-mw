// Independent implementation from docs/specs/visual-treatment.md.
struct Parameters {
    tint: vec4<f32>,
    luminance: vec4<f32>,
    strengths: vec4<f32>, // source-colour coefficient, black, colour, treatment blend
    black_curve: vec4<f32>,
    colour_curve: vec4<f32>,
    tonemap: vec4<f32>, // x: exposure of the fused tone mapping (fs_main_tonemap only), y: brightness
}
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var luma: texture_2d<f32>;
@group(0) @binding(2) var gain: texture_2d<f32>;
@group(0) @binding(3) var samp: sampler;
@group(0) @binding(4) var<uniform> p: Parameters;

struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> VsOut {
    let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
    var out: VsOut;
    out.pos = vec4<f32>(uv * vec2<f32>(2.0, -2.0) + vec2<f32>(-1.0, 1.0), 0.0, 1.0);
    out.uv = uv;
    return out;
}
fn curve(c: vec4<f32>, x: f32) -> f32 {
    let t = clamp(x, 0.0, 1.0);
    let u = 1.0 - t;
    return dot(c, vec4<f32>(u*u*u, 3.0*u*u*t, 3.0*u*t*t, t*t*t));
}
// The graded colour before the final clamp.
fn treated_colour(uv: vec2<f32>) -> vec3<f32> {
    let raw = textureSampleLevel(scene, samp, uv, 0.0).rgb;
    var c = clamp(raw, vec3<f32>(0.0), vec3<f32>(1.0));
    if p.tint.w > 0.5 { c = max(raw,vec3(0.0)); }
    var treated = c;
    if p.strengths.w > 0.0 {
        let local_luma = textureSampleLevel(luma, samp, uv, 0.0).r;
        // The historical Desaturation field weights source colour, not grayscale.
        let base = mix(vec3<f32>(dot(c, p.luminance.xyz)), c, p.strengths.x);
        let black = mix(1.0, curve(p.black_curve, local_luma), p.strengths.y);
        let colour = curve(p.colour_curve, local_luma) * p.strengths.z;
        // The legacy screen gain embeds a vignette. The separate vignette setting owns edge darkening.
        treated = mix(c, base * black + c * p.tint.xyz * colour, p.strengths.w);
    }
    // The scene's brightness (the pursuit look's flash) multiplies the graded colour.
    return treated * p.tonemap.y;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var rgb = max(treated_colour(in.uv), vec3(0.0));
    if p.tint.w <= 0.5 { rgb = min(rgb, vec3(1.0)); }
    if p.tonemap.z > 0.0 {
        // Match the two FP16 writes surrounding grade.wgsl, including its neutral contrast.
        rgb = (quantizeToF16(rgb) - vec3(0.5)) + vec3(0.5);
        let edge = smoothstep(0.3, 1.0, length(in.uv - vec2(0.5)) * 1.41421356);
        rgb = quantizeToF16(max(rgb * mix(1.0, 1.0 - p.tonemap.z, edge), vec3(0.0)));
    }
    return vec4(rgb, 1.0);
}
// ACES fit of tonemap.wgsl, applied to the clamped grade: the tone-mapping pass fused into this one.
fn aces(x: vec3<f32>) -> vec3<f32> {
    let mapped = (x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14);
    return clamp(mapped, vec3<f32>(0.0), vec3<f32>(1.0));
}
@fragment fn fs_main_tonemap(in: VsOut) -> @location(0) vec4<f32> {
    let graded = clamp(treated_colour(in.uv), vec3<f32>(0.0), vec3<f32>(1.0));
    return vec4<f32>(aces(graded * p.tonemap.x), 1.0);
}
