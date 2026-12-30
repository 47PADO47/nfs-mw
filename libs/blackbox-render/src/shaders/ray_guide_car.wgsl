@fragment @early_depth_test(force) fn fs_opaque_guided(in: VsOut) -> @location(0) vec4<f32> {
    let c = shade(in, true);
    rt_guide_store(in.clip.xy);
    return vec4<f32>(c.rgb, select(1.0, c.alpha, material.specular_min.w > 0.5 && globals.fog_range.w < 3.5));
}
