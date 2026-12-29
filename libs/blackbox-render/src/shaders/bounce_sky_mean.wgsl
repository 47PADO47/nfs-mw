// Compute the per-frame normalisation factor that locks the rendered sky's cosine-weighted upper-hemisphere mean
// to the frame's authored ambient exposure while preserving directional sky colour (sunsets, blue shadow sides,
// clouds and fog). Runs as a single invocation with zero workgroup storage (`max_compute_workgroup_storage_size = 256`).
@group(0) @binding(8) var<storage, read_write> sky_scale: vec4<f32>;

const SKY_MEAN_SAMPLES = 64u;
const SKY_LUMA = vec3<f32>(0.24, 0.56, 0.20);

@compute @workgroup_size(1)
fn compute_sky_scale() {
    if bounce.sky_flags.x < 0.5 {
        sky_scale = vec4<f32>(1.0);
        return;
    }
    var sum = vec3<f32>(0.0);
    for (var i = 0u; i < SKY_MEAN_SAMPLES; i++) {
        // Cosine-weighted Fibonacci hemisphere: p(z) = 2z matches the diffuse cosine rays of `trace_bounce`.
        let u = (f32(i) + 0.5) / f32(SKY_MEAN_SAMPLES);
        let z = sqrt(u);
        let r = sqrt(max(1.0 - u, 0.0));
        let angle = f32(i) * 2.39996323;
        sum += raw_sky(vec3<f32>(r * cos(angle), r * sin(angle), z));
    }
    let ambient_lin = open_sky();
    let ambient_luma = dot(ambient_lin, SKY_LUMA);
    if ambient_luma <= 1e-6 {
        sky_scale = vec4<f32>(0.0);
        return;
    }
    let mean = max(sum / f32(SKY_MEAN_SAMPLES), vec3<f32>(1e-4));
    let mean_luma = max(dot(mean, SKY_LUMA), 1e-4);
    let scalar = ambient_luma / mean_luma;
    // Blend per-channel normalisation (keeps authored ambient hue) with scalar luma normalisation (keeps sunset and
    // overcast colour casts), clamped so a dim channel cannot blow up.
    let per_channel = clamp(ambient_lin / mean, vec3<f32>(0.25 * scalar), vec3<f32>(2.5 * scalar));
    let blended = mix(per_channel, vec3<f32>(scalar), 0.35);
    let matched = blended * (ambient_luma / max(dot(mean * blended, SKY_LUMA), 1e-5));
    sky_scale = vec4<f32>(matched, 1.0);
}
