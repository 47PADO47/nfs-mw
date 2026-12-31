// Independent implementation from docs/specs/visual-treatment.md.
struct Parameters {
    tint: vec4<f32>,
    luminance: vec4<f32>,
    strengths: vec4<f32>, // source-colour coefficient, black, colour, treatment blend
    black_curve: vec4<f32>,
    colour_curve: vec4<f32>,
    finish: vec4<f32>, // x: highlight roll-off, y: brightness, z: vignette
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
// Where the roll-off starts, how much of it keeps the hue, and the light it leaves in the deepest shadows.
const KNEE: f32 = 0.55;
const HUE: f32 = 0.65;
const SHADOW_LIFT: f32 = 0.22;
// The untreated light of a lamp or the sun starts here and is certain there. A sunny sidewalk stays below 0.75.
const SOURCE: vec2<f32> = vec2<f32>(0.74, 1.05);
// A light source goes this far past white, so that the vignette after it leaves it white.
const SOURCE_WHITE: f32 = 1.35;
fn rolls_off() -> bool { return p.finish.x > 0.5 && p.tint.w <= 0.5; }
// Light above the knee bends so that `white` arrives at 1. The slope at the knee is 1; a white of 1 bends nothing.
fn bend(x: vec3<f32>, white: f32) -> vec3<f32> {
    let above = max(x - vec3(KNEE), vec3(0.0)) / (1.0 - KNEE);
    let top = (white - KNEE) / (1.0 - KNEE);
    return min(x, vec3(KNEE)) + (1.0 - KNEE) * above / (1.0 + above * (1.0 - 1.0 / top));
}
// All channels together keep the hue of a lamp or of paint, each channel alone keeps light tints bright.
fn roll_off(c: vec3<f32>, white: f32) -> vec3<f32> {
    let peak = max(max(c.r, c.g), max(c.b, 1e-5));
    return mix(bend(c, white), c * (bend(vec3(peak), white).x / peak), HUE);
}
// How much `raw` is a source of light: bright, and in all channels, so that paint and tail lights keep their colour.
fn source(raw: vec3<f32>) -> f32 {
    let light = 0.5 * (min(raw.r, min(raw.g, raw.b)) + dot(raw, vec3<f32>(0.2126, 0.7152, 0.0722)));
    return smoothstep(SOURCE.x, SOURCE.y, light);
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
        var black = mix(1.0, curve(p.black_curve, local_luma), p.strengths.y);
        if rolls_off() { black += SHADOW_LIFT * (1.0 - black) * (1.0 - black); }
        let colour = curve(p.colour_curve, local_luma) * p.strengths.z;
        // The legacy screen gain embeds a vignette. The separate vignette setting owns edge darkening.
        treated = mix(c, base * black + c * p.tint.xyz * colour, p.strengths.w);
        // The tint adds light to a picture that is already full. HDR output has its own mapping for that.
        if rolls_off() {
            // What this grade makes of white here, the brightest it can be.
            let full = mix(dot(vec3(1.0), p.luminance.xyz), 1.0, p.strengths.x) * black + p.tint.xyz * colour;
            let white = max(1.0, mix(1.0, max(full.r, max(full.g, full.b)), p.strengths.w));
            treated = roll_off(max(treated, vec3(0.0)), white);
            treated = mix(treated, vec3(SOURCE_WHITE), source(raw) * p.strengths.w);
        }
    }
    // The scene's brightness (the pursuit look's flash) multiplies the graded colour.
    return treated * p.finish.y;
}
@fragment fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var rgb = max(treated_colour(in.uv), vec3(0.0));
    if p.tint.w <= 0.5 && !rolls_off() { rgb = min(rgb, vec3(1.0)); }
    if p.finish.z > 0.0 {
        // Match the two FP16 writes surrounding grade.wgsl, including its neutral contrast.
        rgb = (quantizeToF16(rgb) - vec3(0.5)) + vec3(0.5);
        let edge = smoothstep(0.3, 1.0, length(in.uv - vec2(0.5)) * 1.41421356);
        rgb = quantizeToF16(max(rgb * mix(1.0, 1.0 - p.finish.z, edge), vec3(0.0)));
    }
    return vec4(rgb, 1.0);
}
