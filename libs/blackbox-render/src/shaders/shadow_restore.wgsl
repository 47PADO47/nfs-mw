// Writes kept depth back into a lamp's shadow map, texel by texel (`shadows/local/restore.rs`).
@group(0) @binding(0) var kept: texture_depth_2d;
@vertex fn vs_main(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
    return vec4<f32>(vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)) * 2.0 - 1.0, 0.0, 1.0);
}
@fragment fn fs_main(@builtin(position) texel: vec4<f32>) -> @builtin(frag_depth) f32 {
    return textureLoad(kept, vec2<i32>(texel.xy), 0);
}
