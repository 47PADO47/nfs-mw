// The last draw of the chain: the 16-bit picture (`src`) to an 8-bit output, with `src2` the noise of `dither.wgsl`.
// The noise stays where it is on the screen; moving noise would shimmer in dark places.
fn finished(colour: vec3<f32>, pixel: vec2<f32>) -> vec4<f32> {
    let at = vec2<i32>(pixel) & (vec2<i32>(textureDimensions(src2)) - 1);
    return vec4(dithered(colour, textureLoad(src2, at, 0).rgb, 255.0), 1.0);
}
@fragment fn fs_copy(in: VsOut) -> @location(0) vec4<f32> {
    return finished(textureLoad(src, vec2<i32>(in.clip.xy), 0).rgb, in.clip.xy);
}
@fragment fn fs_scaled(in: VsOut) -> @location(0) vec4<f32> {
    return finished(textureSampleLevel(src, samp, in.uv, 0.0).rgb, in.clip.xy);
}
