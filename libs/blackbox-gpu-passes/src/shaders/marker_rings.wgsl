// Glowing marker cylinders. Each ring is an emissive annular shell between an inner and an outer radius, traced
// analytically from the camera and clipped against the finished scene depth, so it fades where it meets the
// ground or any other geometry. The light gathered along the ray through the shell gives a natural rim where the
// wall is seen edge on. A thin glow is laid on the ground under the outer wall. The output is added to the image.
struct Globals {
    view_proj: mat4x4<f32>, camera_pos: vec4<f32>, light_dir: vec4<f32>,
    fog_color: vec4<f32>, fog_range: vec4<f32>,
};
@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var scene_depth: texture_depth_2d;
@group(1) @binding(1) var<uniform> inverse_view_proj: mat4x4<f32>;

const TAU: f32 = 6.2831853;
// Proxy margins around the shell: room for the ground glow outside the wall and under the base.
const GLOW_MARGIN: f32 = 0.8;
const BELOW: f32 = 0.8;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) base: vec4<f32>,
    @location(2) @interpolate(flat) color: vec4<f32>,
    @location(3) @interpolate(flat) shape: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32,
    @location(0) base: vec4<f32>, @location(1) color: vec4<f32>, @location(2) shape: vec4<f32>) -> VsOut {
    let corners = array<vec3<f32>, 8>(
        vec3<f32>(-1.0, -1.0, 0.0), vec3<f32>(1.0, -1.0, 0.0),
        vec3<f32>(1.0, 1.0, 0.0), vec3<f32>(-1.0, 1.0, 0.0),
        vec3<f32>(-1.0, -1.0, 1.0), vec3<f32>(1.0, -1.0, 1.0),
        vec3<f32>(1.0, 1.0, 1.0), vec3<f32>(-1.0, 1.0, 1.0));
    let indices = array<u32, 36>(0,2,1,0,3,2, 4,5,6,4,6,7, 0,1,5,0,5,4,
        3,7,6,3,6,2, 0,4,7,0,7,3, 1,2,6,1,6,5);
    let corner = corners[indices[index]];
    let half = base.w + GLOW_MARGIN;
    let bottom = base.z - BELOW;
    let top = base.z + shape.y + 0.05;
    var out: VsOut;
    out.world = vec3<f32>(base.xy + corner.xy * half, mix(bottom, top, corner.z));
    out.clip = globals.view_proj * vec4<f32>(out.world, 1.0);
    out.base = base; out.color = color; out.shape = shape;
    return out;
}

// Entry and exit distances of the ray through an infinite vertical cylinder; empty (x > y) on a miss.
fn cylinder(origin: vec2<f32>, direction: vec2<f32>, radius: f32) -> vec2<f32> {
    let a = dot(direction, direction);
    let b = dot(origin, direction);
    let c = dot(origin, origin) - radius * radius;
    if a < 1e-8 {
        return select(vec2<f32>(1.0, 0.0), vec2<f32>(-1e9, 1e9), c <= 0.0);
    }
    let disc = b * b - a * c;
    if disc <= 0.0 { return vec2<f32>(1.0, 0.0); }
    let root = sqrt(disc);
    return vec2<f32>((-b - root) / a, (-b + root) / a);
}

// Brightest at the ground, fading smoothly to nothing at the top. Below the base it stays at full strength: the shell
// reaches down until the scene depth stops it, so it meets the real ground even where the marker floats above it.
fn vertical_profile(h: f32) -> f32 {
    let fall = 1.0 - clamp(h, 0.0, 1.0);
    return pow(fall, 1.4) * (0.7 + 0.3 * fall);
}

// Slow drifting energy around the ring. Integer angular frequencies keep it seamless.
fn energy(angle: f32, h: f32, time: f32) -> f32 {
    let swirl = sin(angle * 8.0 - time * 0.74 + sin(h * 4.0 + time * 0.9) * 0.6);
    let counter = sin(angle * 13.0 + time * 0.45 + h * 2.5);
    let rise = sin((h * 2.2 - time * 0.35) * TAU);
    return 0.80 + 0.12 * swirl + 0.06 * counter + 0.08 * rise * clamp(1.0 - h, 0.0, 1.0);
}

// Light gathered along one segment of the ray inside the shell.
fn segment(origin: vec3<f32>, direction: vec3<f32>, span: vec2<f32>, base: vec4<f32>, shape: vec4<f32>) -> f32 {
    let extent = span.y - span.x;
    if extent <= 0.0 { return 0.0; }
    var sum = 0.0;
    for (var i = 0u; i < 3u; i++) {
        let p = origin + direction * (span.x + (f32(i) + 0.5) / 3.0 * extent);
        let h = (p.z - base.z) / shape.y;
        let angle = atan2(p.y - base.y, p.x - base.x);
        sum += vertical_profile(h) * energy(angle, h, shape.z);
    }
    return sum / 3.0 * extent;
}

fn clip_span(span: vec2<f32>, limit: vec2<f32>) -> vec2<f32> {
    return vec2<f32>(max(span.x, limit.x), min(span.y, limit.y));
}

fn ring(in: VsOut, front: bool) -> vec4<f32> {
    // Back faces only: one fragment per pixel, also with the camera inside the proxy.
    if front { discard; }
    let base = in.base;
    let shape = in.shape;
    let origin = globals.camera_pos.xyz;
    let direction = normalize(in.world - origin);
    var scene = 1e9;
    var ground = vec3<f32>(0.0);
    var has_ground = false;
    let depth = textureLoad(scene_depth, vec2<i32>(in.clip.xy), 0);
    if depth > 0.0 {
        let size = vec2<f32>(textureDimensions(scene_depth));
        let ndc = vec2<f32>(in.clip.x / size.x * 2.0 - 1.0, 1.0 - in.clip.y / size.y * 2.0);
        let hit = inverse_view_proj * vec4<f32>(ndc, depth, 1.0);
        ground = hit.xyz / hit.w;
        scene = dot(ground - origin, direction);
        has_ground = true;
    }
    // The ray inside the height band, in front of the camera and of the scene.
    let dz = select(direction.z, 1e-6, abs(direction.z) < 1e-6);
    let z0 = (base.z - BELOW - origin.z) / dz;
    let z1 = (base.z + shape.y - origin.z) / dz;
    let limit = vec2<f32>(max(min(z0, z1), 0.0), min(max(z0, z1), scene));
    let local = origin.xy - base.xy;
    let outer = clip_span(cylinder(local, direction.xy, base.w), limit);
    let inner = clip_span(cylinder(local, direction.xy, shape.x), limit);
    var gathered = 0.0;
    if outer.y > outer.x {
        if inner.y > inner.x {
            gathered = segment(origin, direction, vec2<f32>(outer.x, min(outer.y, inner.x)), base, shape)
                + segment(origin, direction, vec2<f32>(max(outer.x, inner.y), outer.y), base, shape);
        } else {
            gathered = segment(origin, direction, outer, base, shape);
        }
    }
    // Normalised so a wall seen face on gathers its thickness; edge on it gathers more, softly limited.
    let thickness = max(base.w - shape.x, 0.02);
    let wall = gathered / thickness;
    var light = wall / (1.0 + 0.4 * wall);
    if has_ground {
        let r = length(ground.xy - base.xy);
        let near_base = 1.0 - smoothstep(0.12, 0.6, abs(ground.z - base.z));
        let edge = (r - base.w) / 0.16;
        let line = exp(-edge * edge);
        let halo = exp(-abs(r - base.w) / 0.55) * 0.35;
        let pulse = 0.85 + 0.15 * sin(shape.z * 1.6 - r * 0.8);
        light += (line * 0.8 + halo) * pulse * near_base;
    }
    let distance = length(in.world - origin);
    let fog = clamp((distance - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001), 0.0, 1.0);
    return vec4<f32>(in.color.rgb * in.color.a * light * shape.w * (1.0 - fog), 0.0);
}

@fragment fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return ring(in, front); }
@fragment fn fs_main_srgb(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    let c = ring(in, front);
    let rgb = select(pow((c.rgb + 0.055) / 1.055, vec3<f32>(2.4)), c.rgb / 12.92, c.rgb <= vec3<f32>(0.04045));
    return vec4<f32>(rgb, c.a);
}
