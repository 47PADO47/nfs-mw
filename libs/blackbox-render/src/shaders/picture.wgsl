// The picture step (docs/colour-looks.md). a: look, its strength, HDR output, how much of the night to lift. b.x: brightness.
// The scene arrives display encoded, with values above 1 while a look is on. The work is done on linear light.
fn decode(c: vec3<f32>) -> vec3<f32> {
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}
fn encode(c: vec3<f32>) -> vec3<f32> {
    return select(1.055 * pow(c, vec3<f32>(1.0 / 2.4)) - 0.055, c * 12.92, c <= vec3<f32>(0.0031308));
}
fn light(c: vec3<f32>) -> f32 { return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722)); }

struct Style {
    exposure: f32,
    contrast: f32,    // exponent around middle grey
    lift: f32,        // extra gain in the deepest shadows
    saturation: f32,
    knee: f32,        // where the highlights start to bend
    white: f32,       // the scene light that becomes display white
    wash: f32,        // how soon light far above white loses its colour
    shadow: vec3<f32>,
    bright: vec3<f32>,
}
fn style(look: u32) -> Style {
    switch look {
        case 2u: { return Style(1.55, 1.26, 0.50, 1.18, 0.42, 8.0, 0.03, vec3(1.05, 1.00, 0.93), vec3(1.05, 1.00, 0.93)); }
        case 3u: { return Style(1.40, 1.00, 1.00, 0.78, 0.30, 9.0, 0.05, vec3(1.09, 1.01, 0.86), vec3(1.10, 1.01, 0.83)); }
        default: { return Style(1.45, 1.08, 0.50, 1.00, 0.42, 8.0, 0.03, vec3(1.07, 1.00, 0.90), vec3(1.03, 1.00, 0.96)); }
    }
}
// Dark places gain most, what is lit keeps its brightness.
fn lift_night(c: vec3<f32>, night: f32) -> vec3<f32> {
    let y = light(c);
    return c * (1.0 + night * (1.5 * exp(-y / 0.03) + 0.35 * (1.0 - smoothstep(0.10, 0.60, y))));
}
// Contrast is a gain on the brightness, so it keeps the colour. It stops darkening before the shadows of a night.
fn grade(scene: vec3<f32>, s: Style) -> vec3<f32> {
    var c = scene * s.exposure;
    let y = max(light(c), 0.00001);
    c *= 1.0 + s.lift * exp(-y / 0.02);
    c *= mix(1.0, pow(y / 0.18, s.contrast - 1.0), smoothstep(0.004, 0.06, y));
    c *= mix(s.shadow, s.bright, smoothstep(0.02, 0.6, light(c)));
    // A muted look mutes surfaces; a lamp brighter than white keeps its colour.
    let lamp = smoothstep(0.8, 3.0, max(c.r, max(c.g, c.b)));
    let saturation = max(s.saturation, mix(s.saturation, 1.0, lamp));
    return max(mix(vec3<f32>(light(c)), c, saturation), vec3<f32>(0.0));
}
// Light above the knee, bent so that `white` arrives at 1.
fn bend(x: vec3<f32>, s: Style) -> vec3<f32> {
    let room = 1.0 - s.knee;
    let t = max(x - s.knee, vec3<f32>(0.0)) / room;
    let w = (s.white - s.knee) / room;
    return min(x, vec3<f32>(s.knee)) + room * min(t * (1.0 + t / (w * w)) / (1.0 + t), vec3<f32>(1.0));
}
// The tone curve. Bending the channels together keeps the colour of a lamp but turns bright yellow orange; bending each
// alone keeps yellow but bleaches lamps. A mix of both does neither.
fn shoulder(c: vec3<f32>, s: Style) -> vec3<f32> {
    let peak = max(c.r, max(c.g, c.b));
    if peak <= s.knee { return c; }
    let shown = bend(vec3<f32>(peak), s).x;
    let together = mix(c * (shown / peak), vec3<f32>(shown), 1.0 - 1.0 / (s.wash * (peak - shown) + 1.0));
    return mix(bend(c, s), together, 0.6);
}
@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    var scene = max(textureLoad(src, vec2<i32>(in.clip.xy), 0).rgb, vec3<f32>(0.0)) * params.b.x;
    let hdr = params.a.z > 0.5;
    if params.a.w > 0.0 { scene = encode(lift_night(decode(scene), params.a.w)); }
    var plain = scene;
    if !hdr { plain = min(scene, vec3<f32>(1.0)); }
    let look = u32(params.a.x);
    if look == 0u { return vec4<f32>(plain, 1.0); }
    let s = style(look);
    var c = grade(decode(scene), s);
    if !hdr { c = shoulder(c, s); }
    return vec4<f32>(mix(plain, encode(c), params.a.y), 1.0);
}
