// Only add the lift the flash has not already supplied. Never turn a pulse into a negative correction.
@fragment fn apply(in: VsOut) -> @location(0) vec4<f32> {
    let c = textureLoad(src, vec2<i32>(in.clip.xy), 0).rgb;
    let ev = params.a.x;
    if ev <= 0.0 { return vec4<f32>(c * exp2(ev), 1.0); }
    let gain = exp2(max(ev - params.a.y, 0.0));

    // Ease back to unity near display white. One gain for all channels preserves hue
    // and leaves already bright sources intact for the bloom pass.
    let peak = max(c.r, max(c.g, c.b));
    let t = clamp(peak / 0.85, 0.0, 1.0);
    let lift = gain / (1.0 + (gain - 1.0) * t * t);
    return vec4<f32>(c * lift, 1.0);
}
