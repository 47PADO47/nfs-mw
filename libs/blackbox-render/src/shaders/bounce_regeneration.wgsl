// What AMD Ray Regeneration reads besides the noisy light, at half size (`gpu/bounce/regeneration.rs`).
// View depth, octahedral normal, 1 where there is a surface.
@group(0) @binding(1) var surface: texture_2d<f32>;
@group(0) @binding(2) var motion: texture_2d<f32>;
@group(0) @binding(3) var out_depth: texture_storage_2d<r32float, write>;
@group(0) @binding(4) var out_motion: texture_storage_2d<rgba16float, write>;
@group(0) @binding(5) var out_normals: texture_storage_2d<rgba16float, write>;

@compute @workgroup_size(8, 8)
fn prepare(@builtin(global_invocation_id) id: vec3<u32>) {
    let cell = vec2<i32>(id.xy);
    if any(cell >= vec2<i32>(bounce.size.zw)) { return; }
    let here = textureLoad(surface, cell, 0);
    let moved = textureLoad(motion, cell_pixel(cell), 0);
    // Off the screen, so no history is taken: a point with none must not look as if it stood still.
    var step = vec3<f32>(4.0, 4.0, 0.0);
    if here.w > 0.5 && bounce.view.w > 0.5 && moved.w > 0.5 && moved.z > 0.0 {
        // The view looks down its negative z, so the signed depth is minus the distance along it.
        step = vec3<f32>(moved.xy, here.x - moved.z);
    }
    textureStore(out_depth, cell, vec4<f32>(select(0.0, -here.x, here.w > 0.5)));
    textureStore(out_motion, cell, vec4<f32>(step, 0.0));
    // Fully rough, material 0.
    textureStore(out_normals, cell, vec4<f32>(here.yz * 0.5 + 0.5, 1.0, 0.0));
}
