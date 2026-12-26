struct Vertex {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) @interpolate(flat) transform: vec4<f32>,
    @location(2) @interpolate(flat) gain: vec2<f32>,
    // Shape, stretch and angle of a drop of water; no stretch for a displacement texture.
    @location(3) @interpolate(flat) water: vec3<f32>,
}
@group(0) @binding(0) var scene: texture_2d<f32>;
@group(0) @binding(1) var displacement: texture_2d<f32>;
@group(0) @binding(2) var samp: sampler;
@vertex fn vs_main(@location(0) position: vec2<f32>, @location(1) uv: vec2<f32>,
    @location(2) transform: vec4<f32>, @location(3) gain: vec2<f32>, @location(4) water: vec3<f32>) -> Vertex {
    var out: Vertex;
    out.position = vec4(position, 0.0, 1.0);
    out.uv = uv;
    out.transform = transform;
    out.gain = gain;
    out.water = water;
    return out;
}

// Beyond the edge of the picture a drop shows it mirrored.
fn mirrored(uv: vec2<f32>) -> vec2<f32> {
    return clamp(1.0 - abs(1.0 - abs(uv)), vec2<f32>(0.0), vec2<f32>(1.0));
}

// `p` runs from -1 to 1 over the drop's square.
fn water_drop(in: Vertex) -> vec4<f32> {
    let p = in.uv;
    let shape = in.water.x * 6.2831853;
    let c = cos(in.water.z);
    let s = sin(in.water.z);
    // y along the way it runs, with the narrow end behind.
    var q = vec2<f32>(p.x * c + p.y * s, p.y * c - p.x * s);
    q.x *= in.water.y * (1.0 - 0.3 * (in.water.y - 1.0) * q.y);
    let around = atan2(q.y, q.x);
    let edge = 0.88 + 0.06 * sin(2.0 * around + shape * 3.7) + 0.04 * sin(3.0 * around + shape * 7.1)
        + 0.02 * sin(5.0 * around + shape * 11.3);
    let size = vec2<f32>(textureDimensions(scene));
    let radius = max(in.transform.w * size.y, 0.5);
    let span = length(q) / edge;
    let cover = 1.0 - smoothstep(1.0 - 1.5 / radius, 1.0 + 0.5 / radius, span);
    if cover <= 0.0 { return vec4<f32>(0.0); }
    let d = min(span, 1.0);
    // Its middle is a lens with the scene upside down; towards the rim it takes in ever more of it.
    let bend = 0.13 + 0.30 * d * d;
    let aspect = vec2<f32>(size.y / size.x, 1.0);
    let at = in.transform.xy - p * bend * aspect;
    // One pixel of the drop covers many of the scene: a disc of samples stands for them.
    let reach = aspect * (1.8 * bend / radius);
    var light = vec3<f32>(0.0);
    var brightest = 0.0;
    for (var i = 0; i < 12; i++) {
        let turn = f32(i) * 2.3999632;
        let there = at + reach * sqrt((f32(i) + 0.5) / 12.0) * vec2<f32>(cos(turn), sin(turn));
        let seen = textureSampleLevel(scene, samp, mirrored(there), 0.0).rgb;
        light += seen / 12.0;
        brightest = max(brightest, max(seen.r, max(seen.g, seen.b)));
    }
    let rim = 1.0 - 0.5 * smoothstep(0.62, 1.0, d);
    // The light from above on its upper side, as bright as what is around it.
    let glint = (p - vec2<f32>(-0.34, -0.42)) / vec2<f32>(0.17, 0.12);
    let shine = exp(-dot(glint, glint)) * 0.35 * brightest;
    return vec4<f32>((light * rim + vec3<f32>(shine)) * in.gain.y, cover * clamp(in.gain.x, 0.0, 1.0));
}

@fragment fn fs_main(in: Vertex) -> @location(0) vec4<f32> {
    if in.water.y > 0.0 { return water_drop(in); }
    let offset = textureSampleLevel(displacement, samp, in.uv, 0.0);
    let uv = offset.gb * in.transform.zw + in.transform.xy;
    let color = textureSampleLevel(scene, samp, uv, 0.0).rgb * in.gain.y;
    return vec4(color, clamp(offset.a * in.gain.x, 0.0, 1.0));
}
