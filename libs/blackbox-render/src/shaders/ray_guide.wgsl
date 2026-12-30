// What DLSS Ray Reconstruction learns about the reflections the colour pass traces (`reconstruction_guides.wgsl`).
// x: metres from the surface to the reflected image, y: roughness of the mirroring surface, negative to keep the
// prepass value, w: 1 where a ray was traced. The depth test runs before the shader, so hidden pixels write nothing.
@group(4) @binding(2) var rt_mirror: texture_storage_2d<rgba16float, write>;
fn rt_guide_store(clip: vec2<f32>) {
    if rt_guide.w > 0.0 { textureStore(rt_mirror, vec2<i32>(clip), rt_guide); }
}
