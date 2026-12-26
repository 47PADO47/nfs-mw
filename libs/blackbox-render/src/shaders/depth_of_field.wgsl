// The scene depth can be smaller than the resolved colour. Map both via UV,
// including under temporal upscaling. No history is carried across cuts.
fn distance_at(uv: vec2<f32>) -> f32 {
    let size = vec2<i32>(textureDimensions(src2));
    let coord = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1);
    return min(100000.0, params.a.z / max(textureLoad(src2, coord, 0), 0.000001));
}

fn defocus(z: f32) -> f32 {
    return saturate(max(params.a.x - z, z - params.a.y) * params.a.w);
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    let uv = in.uv;
    let center = textureSampleLevel(src, samp, uv, 0.0);
    let z = distance_at(uv);
    let amount = defocus(z);
    let size = vec2<f32>(textureDimensions(src));
    let radius = amount * (size.y / 180.0);
    if radius < 0.5 {
        return center;
    }

    // Spiral disc with a fixed screen-space orientation. Reject taps from
    // focused objects and the opposite side of the focal plane. This keeps
    // a sharp foreground silhouette out of the blurred background.
    var sum = center.rgb;
    var weight = 1.0;
    var direction = vec2<f32>(1.0, 0.0);
    for (var i = 0u; i < 16u; i++) {
        let step = sqrt((f32(i) + 0.5) / 16.0);
        let point = uv + direction * radius * step / size;
        let other = distance_at(point);
        let same_side = (z < params.a.x) == (other < params.a.x);
        let w = select(0.0, smoothstep(0.0, amount, defocus(other)), same_side);
        sum += w * textureSampleLevel(src, samp, point, 0.0).rgb;
        weight += w;
        direction = mat2x2<f32>(-0.737369, 0.675490, -0.675490, -0.737369) * direction;
    }
    return vec4<f32>(mix(center.rgb, sum / weight, smoothstep(0.5, 1.5, radius)), center.a);
}
