// Lays all fireballs of a view over the scene at once: tones the light that they add up to, and bends what is seen
// through their thin parts.

struct FlameView {
    inverse_view_proj: mat4x4<f32>,
    region: vec4<f32>,  // of the backdrop in the view, in pixels; empty without one
    gather: vec4<f32>,  // of the gathered fire
    screen: vec4<f32>,  // size of the view, time, raggedness
};
@group(1) @binding(0) var fire: texture_2d<f32>;
@group(2) @binding(0) var scene_depth: texture_depth_2d;
@group(2) @binding(1) var<uniform> view: FlameView;
@group(2) @binding(2) var backdrop: texture_2d<f32>;
@group(2) @binding(3) var turbulence: texture_3d<f32>;
@group(2) @binding(4) var tiling: sampler;

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let corner = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4<f32>(corner * 2.0 - 1.0, 0.0, 1.0);
}

fn lay(at: vec2<f32>, srgb: bool) -> vec4<f32> {
    let gas = textureLoad(fire, vec2<i32>(at - view.gather.xy), 0);
    let cover = gas.a;
    if cover <= 0.001 { discard; }
    var color = gas.rgb;
    let depth = textureLoad(scene_depth, vec2<i32>(at), 0);
    let height = view.screen.y;
    let texel = at - view.region.xy;
    var bright = 0.0;
    var plain = vec3<f32>(0.0);
    var refracted = vec3<f32>(0.0);
    var bent = 0.0;
    if all(texel >= vec2<f32>(0.5)) && all(texel < view.region.zw) {
        // Look at the surroundings, not at one pixel: neither the grain of the road nor the edge of a shadow may print
        // through the gas.
        var scene = vec3<f32>(0.0);
        for (var i = 0u; i < 20u; i++) {
            let turn = f32(i) * 2.39996;
            let offset = vec2<f32>(cos(turn), sin(turn)) * sqrt((f32(i) + 0.5) / 20.0) * height * 0.085;
            scene += textureLoad(backdrop, vec2<i32>(clamp(texel + offset, vec2<f32>(0.0), view.region.zw - 1.0)), 0).rgb;
        }
        bright = smoothstep(0.070, 0.62, dot(scene / 20.0, vec3<f32>(0.2126, 0.7152, 0.0722)));
        // Hot gas bends what is seen through its thin parts.
        let p = vec3<f32>(at / height * vec2<f32>(7.0, 5.0), view.screen.z * 0.9);
        let wave = (textureSampleLevel(turbulence, tiling, p - vec3<f32>(0.0, view.screen.z * 1.7, 0.0), 0.0) * 2.55 - 1.275).xy;
        let moved = texel + clamp(wave * height * 0.0014, vec2<f32>(-3.0), vec2<f32>(3.0)) * min(view.screen.w, 1.0);
        if all(moved >= vec2<f32>(0.5)) && all(moved <= view.region.zw - 0.5) {
            let neighbour = textureLoad(scene_depth, vec2<i32>(moved + view.region.xy), 0);
            bent = smoothstep(0.0, 0.25, cover) * (1.0 - smoothstep(0.0001, 0.001, max(neighbour - depth, 0.0)));
            plain = textureLoad(backdrop, vec2<i32>(texel), 0).rgb;
            refracted = textureLoad(backdrop, vec2<i32>(moved), 0).rgb;
        }
    }
    // Roll the whole colour off together, so the hue survives over a sunlit road.
    let peak = max(color.r, max(color.g, color.b));
    let level = mix(0.84, 0.94, bright) * (1.0 - exp(-peak * mix(0.80, 1.25, bright))) * (0.80 + 0.10 * log2(1.0 + peak));
    color *= level / max(peak, 1e-6);
    let extinction = min(0.94, cover * min(1.0, level * mix(0.80, 1.25, bright)));
    if srgb {
        // The target cannot take a difference, which may be negative.
        color = select(pow((color + 0.055) / 1.055, vec3<f32>(2.4)), color / 12.92, color <= vec3<f32>(0.04045));
        let replaced = bent * (1.0 - extinction);
        return vec4<f32>(color + refracted * replaced, extinction + replaced);
    }
    return vec4<f32>(color + (refracted - plain) * bent * (1.0 - extinction), extinction);
}

@fragment fn fs_main(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return lay(at.xy, false);
}
@fragment fn fs_main_srgb(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
    return lay(at.xy, true);
}
