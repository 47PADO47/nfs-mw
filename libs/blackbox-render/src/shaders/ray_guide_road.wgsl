@fragment @early_depth_test(force) fn fs_opaque_guided(in: Output) -> @location(0) vec4<f32> {
    let colour = shade(in, true).rgb;
    rt_guide_store(in.clip.xy);
    return vec4(colour, 1.0);
}
