// Shared cell addressing for the world-space light cache (`gpu/bounce/cache.rs`).
// Used by both the path tracer (`diffuse_path.wgsl`, read-write) and reflection hits (`ray_reflection.wgsl`, read-only)
// so both map every world point and surface normal to the exact same cell.
const CACHE_PROBES = 8u;
const NO_CELL = 0xffffffffu;
// Samples before a cell's light is taken as settled.
const SETTLED = 12.0;

// A 3-in 3-out integer hash of the PCG family (Jarzynski and Olano, 2020).
fn cache_hash(v: vec3<u32>) -> vec3<u32> {
    var p = v * 1664525u + 1013904223u;
    p.x += p.y * p.z; p.y += p.z * p.x; p.z += p.x * p.y;
    p ^= p >> vec3<u32>(16u);
    p.x += p.y * p.z; p.y += p.z * p.x; p.z += p.x * p.y;
    return p;
}

// Half a metre near the camera, twice that with each doubling of the distance.
fn cell_size(point: vec3<f32>, camera: vec3<f32>) -> f32 {
    return 0.5 * exp2(floor(log2(1.0 + distance(point, camera) / 24.0)));
}

// First table index (`x`) and non-zero cell tag (`y`) for `point` facing `normal` at `size`.
fn cell_address(point: vec3<f32>, normal: vec3<f32>, size: f32) -> vec2<u32> {
    let along = abs(normal);
    var side = vec2<f32>(0.0, normal.x);
    if along.y > along.x { side = vec2<f32>(1.0, normal.y); }
    if along.z > max(along.x, along.y) { side = vec2<f32>(2.0, normal.z); }
    let facing = u32(side.x) * 2u + u32(side.y < 0.0);
    // The quarter keeps level ground at a whole height off the border of two cells.
    let place = bitcast<vec3<u32>>(vec3<i32>(floor(point / size + 0.25)));
    let mixed = cache_hash(place + vec3<u32>(facing * 0x1f123bb5u, bitcast<u32>(size), facing));
    return vec2<u32>(mixed.x, max(mixed.y, 1u));
}
