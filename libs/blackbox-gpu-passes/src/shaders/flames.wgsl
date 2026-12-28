// WGSL adaptation of mattatz/THREE.Fire/FireShader.js (MIT), commit pinned in docs/enhanced-exhaust.md.
// Copyright (c) 2015 mattatz
//
// Permission is hereby granted, free of charge, to any person obtaining a copy
// of this software and associated documentation files (the "Software"), to deal
// in the Software without restriction, including without limitation the rights
// to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
// copies of the Software, and to permit persons to whom the Software is
// furnished to do so, subject to the following conditions:
// The above copyright notice and this permission notice shall be included in all
// copies or substantial portions of the Software.
// THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
// IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
// FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
// AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
// LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
// OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

struct Globals {
    view_proj: mat4x4<f32>, camera_pos: vec4<f32>, light_dir: vec4<f32>,
    fog_color: vec4<f32>, fog_range: vec4<f32>,
};
@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var fire_texture: texture_2d<f32>;
@group(1) @binding(1) var fire_sampler: sampler;
@group(2) @binding(0) var scene_depth: texture_depth_2d;
struct FlameView {
    inverse_view_proj: mat4x4<f32>,
    region: vec4<f32>,
};
@group(2) @binding(1) var<uniform> view: FlameView;
@group(2) @binding(2) var backdrop: texture_2d<f32>;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) world: vec3<f32>,
    @location(1) @interpolate(flat) inverse0: vec4<f32>,
    @location(2) @interpolate(flat) inverse1: vec4<f32>,
    @location(3) @interpolate(flat) inverse2: vec4<f32>,
    @location(4) @interpolate(flat) inverse3: vec4<f32>,
    @location(5) @interpolate(flat) parameters: vec4<f32>,
    @location(6) @interpolate(flat) root: vec4<f32>,
    @location(7) @interpolate(flat) tail: vec4<f32>,
    @location(8) @interpolate(flat) shape: vec4<f32>,
    @location(9) @interpolate(flat) root_color: vec4<f32>,
    @location(10) @interpolate(flat) tail_color: vec4<f32>,
    @location(11) @interpolate(flat) contact_plane: vec4<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32,
    @location(0) m0: vec4<f32>, @location(1) m1: vec4<f32>,
    @location(2) m2: vec4<f32>, @location(3) m3: vec4<f32>,
    @location(4) i0: vec4<f32>, @location(5) i1: vec4<f32>,
    @location(6) i2: vec4<f32>, @location(7) i3: vec4<f32>, @location(8) parameters: vec4<f32>,
    @location(9) root: vec4<f32>, @location(10) tail: vec4<f32>, @location(11) shape: vec4<f32>,
    @location(12) root_color: vec4<f32>, @location(13) tail_color: vec4<f32>,
    @location(14) contact_plane: vec4<f32>) -> VsOut {
    let corners = array<vec3<f32>, 8>(
        vec3<f32>(-0.5, -0.5, -0.5), vec3<f32>(0.5, -0.5, -0.5),
        vec3<f32>(0.5, 0.5, -0.5), vec3<f32>(-0.5, 0.5, -0.5),
        vec3<f32>(-0.5, -0.5, 0.5), vec3<f32>(0.5, -0.5, 0.5),
        vec3<f32>(0.5, 0.5, 0.5), vec3<f32>(-0.5, 0.5, 0.5));
    let indices = array<u32, 36>(0,2,1,0,3,2, 4,5,6,4,6,7, 0,1,5,0,5,4,
        3,7,6,3,6,2, 0,4,7,0,7,3, 1,2,6,1,6,5);
    var out: VsOut;
    out.world = (mat4x4<f32>(m0,m1,m2,m3) * vec4<f32>(corners[indices[index]], 1.0)).xyz;
    out.clip = globals.view_proj * vec4<f32>(out.world, 1.0);
    out.inverse0 = i0; out.inverse1 = i1; out.inverse2 = i2; out.inverse3 = i3;
    out.parameters = parameters;
    out.root = root; out.tail = tail; out.shape = shape;
    out.root_color = root_color; out.tail_color = tail_color;
    out.contact_plane = contact_plane;
    return out;
}

// A rolling pocket of displaced gas. Move detail from the middle to the rim
// as it expands. Keep the edges thin so the last wisps dissolve independently.
fn sample_billow(local: vec3<f32>, phase: f32, seed: f32, root: vec4<f32>, tail: vec4<f32>,
    root_color: vec4<f32>, tail_color: vec4<f32>, plane: vec4<f32>) -> vec4<f32> {
    let pos = local * 2.0;
    let r = length(pos);
    if r >= 1.0 { return vec4<f32>(0.0); }
    let scroll = vec3<f32>(seed, -phase * 1.4, seed * 0.3);
    let p = pos * (1.0 + phase * 0.7) + scroll;
    let roll = snoise(p);
    let fine = snoise(p * 2.4 + vec3<f32>(roll * 0.45)) + 0.45 * snoise(p * 4.8);
    let shell = r + (roll * 0.41 + fine * 0.28) * min(1.3, tail.w * 2.3);
    let wall = select(1.0, smoothstep(0.0, 0.06, dot(plane, vec4<f32>(local, 1.0))), dot(plane.xyz, plane.xyz) > 0.0);
    let mass = (1.0 - smoothstep(0.18, 0.91, shell + phase * 0.32)) * (1.0 - smoothstep(0.66, 1.0, r));
    let strands = 1.0 - smoothstep(0.0, 0.24, abs(shell - 0.49));
    let density = wall * root.w * mass * (0.045 + 0.17 * strands);
    // The thin outer gas loses its flame tint first. A small amount of
    // scattered light still picks up the outlet colour in the dense folds.
    let hot = (1.0 - smoothstep(0.10, 0.64, phase)) * (0.50 + 0.50 * strands);
    let palette = mix(root_color.rgb, tail_color.rgb, 0.19);
    let vapour = mix(vec3<f32>(0.95, 0.97, 1.0), palette, 0.59 * hot);
    let colour = vapour * (0.87 + 0.13 * strands);
    return vec4<f32>(colour * density, density);
}

fn sample_fire(local: vec3<f32>, time: f32, seed: f32, blue: f32, swell: f32,
    root: vec4<f32>, tail: vec4<f32>, shape: vec4<f32>, root_color: vec4<f32>, tail_color: vec4<f32>, contact_plane: vec4<f32>) -> vec4<f32> {
    if blue >= 2.0 {
        return sample_billow(local, blue - 2.0, seed, root, tail, root_color, tail_color, contact_plane);
    }
    let height = (local.y + 0.5) / swell;
    if height <= 0.0 || height >= 1.0 { return vec4<f32>(0.0); }
    let radial_scale = 3.4 * shape.z;
    // One centreline for all forces. Use unswelled height to match world contact probes.
    let tip = max((local.y + 0.5 - 0.35) / 0.65, 0.0);
    let displacement = shape.xy * tip * tip;
    let wall_distance = dot(contact_plane, vec4<f32>(local, 1.0));
    let has_contact = dot(contact_plane.xyz, contact_plane.xyz) > 0.000001;
    let contact = select(0.0, 1.0 - smoothstep(0.02, 0.16, wall_distance), has_contact);
    let wall_fade = select(1.0, smoothstep(0.004, 0.06, wall_distance), has_contact);
    if wall_fade <= 0.0 { return vec4<f32>(0.0); }
    // A confined jet broadens near contact, then fades before entering the surface.
    let spread = smoothstep(0.0, 0.37, height);
    let taper = 1.0 - 0.56 * smoothstep(0.22, 0.92, height);
    let radius = mix(0.76 + 0.27 * spread, (0.60 + 0.17 * spread) * taper, blue);
    let width = radius * (1.0 + 0.45 * contact * spread);
    let radial = (local.xz - displacement) * radial_scale;
    let shear = tail.w * height * mix(1.0, 0.79, blue);
    let reach = 1.65 * width + 1.4 * shear;
    if dot(radial, radial) >= reach * reach { return vec4<f32>(0.0); }

    // Transport the large bend and fine detail downstream at the same speed.
    // The shear layer starts at the lip and breaks apart faster than the centre.
    let flow = 2.45 * height - 0.38 * time;
    let bend = vec2<f32>(snoise(vec3<f32>(flow, seed, 3.1)), snoise(vec3<f32>(seed, flow, 17.7)));
    let q = (radial + bend * shear * 0.82) / width;
    let r = length(q);
    if r >= 1.65 { return vec4<f32>(0.0); }
    let p = vec3<f32>(q.x * 1.55, flow, q.y * 1.55 + seed);
    let eddy = snoise(p) + 0.45 * snoise(p * 2.0) + 0.2 * snoise(p * 4.0);
    let age = clamp(height + shear * (0.59 * eddy + 0.32 * bend.y), 0.0, 1.0);
    let rim = max(0.0, r + eddy * shear * 0.55);
    // The original lookup describes a hollow reaction front. Add light from
    // inside it and a softer, optically thin envelope around the hot gas.
    let uv = vec2<f32>(min(rim, 1.0), 0.88 - age * 0.78);
    let source = textureSampleLevel(fire_texture, fire_sampler, uv, 0.0).rgb;
    let core = (1.0 - smoothstep(0.05, 0.51, rim)) * (1.0 - smoothstep(0.19, 0.64, age));
    let envelope = (1.0 - smoothstep(0.0, 1.65, r)) * (1.0 - smoothstep(0.10, 0.78, height));
    let fade = (1.0 - smoothstep(0.41, 0.94, age)) * (1.0 - smoothstep(0.70, 1.0, height));
    let front = source.r * (1.0 - smoothstep(0.82, 1.0, rim));
    let density = (front + 0.44 * core + 0.023 * envelope) * fade * wall_fade * root.w;
    // Keep a cooler translucent sheath around the white spindle. Warmer
    // filaments develop downstream as the outer layer breaks up.
    let gradient = smoothstep(0.13, 0.60, age + 0.095 * eddy * tail.w);
    let ice = mix(vec3<f32>(0.045, 0.26, 0.93), vec3<f32>(0.29, 0.98, 1.36), 1.0 - smoothstep(0.22, 0.89, rim));
    let honey = mix(vec3<f32>(1.25, 0.85, 0.44), vec3<f32>(1.16, 1.01, 0.71), envelope);
    let white = core * smoothstep(0.015, 0.22, height) * (0.90 + 0.10 * bend.x);
    let hot = mix(mix(ice, honey, gradient), vec3<f32>(1.70, 1.84, 1.87), white);
    let palette = mix(root_color, tail_color, gradient);
    let tint = mix(root.rgb, tail.rgb, gradient);
    let recoloured = palette.rgb * max(hot.r, max(hot.g, hot.b));
    var emission = mix(hot * tint, recoloured, clamp(palette.a, 0.0, 1.0));
    if blue < 0.5 {
        let pulse = mix(root_color.rgb, tail_color.rgb, smoothstep(0.02, 0.30, age));
        let incandescent = mix(pulse * 1.55, vec3<f32>(2.65, 2.24, 1.68), core);
        emission = mix(vec3<f32>(1.0, 0.44, 0.08), incandescent, shape.w);
    }
    return vec4<f32>(emission * density, density);
}

// Calculate the optical disturbance in the same clipped volume as emission.
// Thin gas still refracts when it is too cool to emit visible light.
fn shimmer(in: VsOut, origin: vec3<f32>, direction: vec3<f32>, start: f32, end: f32) -> vec3<f32> {
    let gas = in.parameters.z >= 2.0;
    let axis_distance = -dot(origin.xz, direction.xz) / max(1e-5, dot(direction.xz, direction.xz));
    let t = select(axis_distance, -dot(origin, direction), gas);
    let p = origin + direction * clamp(t, start, end);
    let h = p.y + 0.5;
    let tip = max((h - 0.35) / 0.65, 0.0);
    let q = (p.xz - in.shape.xy * tip * tip) * in.shape.z;
    let radius = select(length(q) * 2.22, length(p) * 2.0, gas);
    let falloff = (1.0 - smoothstep(0.18, 0.98, radius)) * smoothstep(0.0, 0.23, h)
        * (1.0 - smoothstep(0.74, 1.0, h));
    let wall = dot(in.contact_plane, vec4<f32>(p, 1.0));
    if falloff <= 0.0 || wall < 0.0 || in.tail.w <= 0.0 { return vec3<f32>(0.0); }
    let field = vec3<f32>(q.x * 4.1 + in.parameters.y, h * 2.8 - in.parameters.x * 0.37, q.y * 4.1);
    let wave = vec2<f32>(snoise(field), snoise(field + vec3<f32>(4.2, 1.5, 6.7)));
    let height = f32(textureDimensions(scene_depth).y);
    let offset = clamp(wave * height * 0.00155, vec2<f32>(-4.0), vec2<f32>(4.0));
    let power = min(1.0, abs(in.parameters.w) * in.root.w * in.tail.w * 1.6);
    return vec3<f32>(offset, falloff * power * smoothstep(0.0, 0.17, end - start));
}

fn flame(in: VsOut, front: bool, srgb: bool) -> vec4<f32> {
    // A reflected marker reverses triangle winding. Keep the same geometric exit faces.
    if front == (in.parameters.w > 0.0) { discard; }
    let inverse = mat4x4<f32>(in.inverse0, in.inverse1, in.inverse2, in.inverse3);
    let origin = (inverse * vec4<f32>(globals.camera_pos.xyz, 1.0)).xyz;
    let back = (inverse * vec4<f32>(in.world, 1.0)).xyz;
    let direction = normalize(back - origin);
    // Avoid 0/0 for axial views. The signs of near-zero components do not affect a ray inside that slab.
    let safe = select(vec3<f32>(1e-6), direction, abs(direction) > vec3<f32>(1e-6));
    let a = (vec3<f32>(-0.5) - origin) / safe;
    let b = (vec3<f32>(0.5) - origin) / safe;
    let lo = min(a, b); let hi = max(a, b);
    let start = max(max(max(lo.x, lo.y), lo.z), 0.0);
    var end = min(min(hi.x, hi.y), hi.z);
    let pixel = vec2<i32>(in.clip.xy);
    let depth = textureLoad(scene_depth, pixel, 0);
    if depth > 0.0 {
        let size = vec2<f32>(textureDimensions(scene_depth));
        let ndc = vec2<f32>(in.clip.x / size.x * 2.0 - 1.0, 1.0 - in.clip.y / size.y * 2.0);
        let hit = view.inverse_view_proj * vec4<f32>(ndc, depth, 1.0);
        let local_hit = (inverse * vec4<f32>(hit.xyz / hit.w, 1.0)).xyz;
        end = min(end, dot(local_hit - origin, direction));
    }
    if end <= start { return vec4<f32>(0.0); }
    // Fixed work per covered pixel; optical distance keeps oblique views from gaining brightness.
    let samples = select(u32(clamp(24.0 * in.shape.z / 1.5, 24.0, 64.0)), 16u, in.parameters.z >= 2.0);
    let step_length = (end - start) / f32(samples);
    let optical_step = step_length * length(direction * vec3<f32>(in.shape.z, 1.0, in.shape.z));
    let time = in.parameters.x;
    let seed = in.parameters.y;
    // Continuous, aperiodic pressure variation from the reference simplex noise. No frame RNG.
    let swell = 0.94 + 0.08 * snoise(vec3<f32>(time * 0.23, seed, 5.3));
    let flicker = 0.97 + 0.055 * snoise(vec3<f32>(seed, time * 0.61, 19.1));
    var color = vec3<f32>(0.0);
    var transmission = 1.0;
    for (var sample = 0u; sample < samples; sample++) {
        let p = origin + direction * (start + (f32(sample) + 0.5) * step_length);
        let fire = sample_fire(p, time, seed, in.parameters.z, swell, in.root, in.tail, in.shape, in.root_color, in.tail_color, in.contact_plane);
        // Integrate this segment with its own attenuation, including the first
        // samples in an axial view where the optical path is longest.
        let absorbed = 1.0 - exp(-fire.a * optical_step * 8.0);
        color += transmission * fire.rgb * (2.5 * absorbed / max(fire.a, 1e-6));
        transmission *= 1.0 - absorbed;
    }
    let distance = length(in.world - globals.camera_pos.xyz);
    let fog = clamp((distance - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001), 0.0, 1.0);
    let at = in.clip.xy - view.region.xy;
    var light = 0.0;
    var refracted = vec3<f32>(0.0);
    var amount = 0.0;
    if all(at >= vec2<f32>(0.5)) && all(at < view.region.zw) {
        let size = vec2<f32>(textureDimensions(backdrop));
        let scene = textureLoad(backdrop, vec2<i32>(at), 0).rgb;
        light = smoothstep(0.070, 0.62, dot(scene, vec3<f32>(0.2126, 0.7152, 0.0722)));
        let heat = shimmer(in, origin, direction, start, end);
        let sample_at = at + heat.xy;
        if heat.z > 0.0 && all(sample_at >= vec2<f32>(0.5)) && all(sample_at <= view.region.zw - 0.5) {
            let neighbor = textureLoad(scene_depth, vec2<i32>(in.clip.xy + heat.xy), 0);
            let behind = 1.0 - smoothstep(0.0001, 0.001, max(neighbor - depth, 0.0));
            amount = heat.z * behind * 0.62 * (1.0 - smoothstep(6.0, 22.0, distance));
            refracted = textureSampleLevel(backdrop, fire_sampler, sample_at / size, 0.0).rgb;
        }
    }
    let gas = in.parameters.z >= 2.0;
    let strength = abs(in.parameters.w);
    let scatter = color;
    color *= strength * flicker;
    // Roll the whole colour toward the shoulder together to preserve the
    // hue over bright pavement. In the dark, keep detail in the hottest core.
    let peak = max(color.r, max(color.g, color.b));
    let level = mix(1.10, 0.84, light) * (1.0 - exp(-peak * 1.32));
    color *= level / max(peak, 1e-6);
    var extinction = min(0.96, level * mix(0.72, 1.14, light));
    if gas {
        // Scattering replaces a fraction of the background instead of
        // applying the bright core's tone curve to the whole pocket.
        let phase = in.parameters.z - 2.0;
        let fade = 1.0 - smoothstep(0.38, 0.84, phase);
        extinction = min(0.66, (1.0 - transmission) * strength * 1.18) * fade;
        let ambient = mix(0.56, 0.68, light);
        let warmth = 0.13 * (1.0 - smoothstep(0.12, 0.55, phase));
        let tint = scatter / max(2.5 * (1.0 - transmission), 1e-5);
        color = tint * (ambient + warmth) * extinction;
    }
    if srgb {
        let weight = select(1.0, max(extinction, 1e-5), gas);
        let rgb = color / weight;
        color = weight * select(pow((rgb + 0.055) / 1.055, vec3<f32>(2.4)), rgb / 12.92, rgb <= vec3<f32>(0.04045));
    }
    let coverage = amount * (1.0 - extinction);
    return vec4<f32>(color + refracted * coverage, extinction + coverage) * (1.0 - fog);
}
@fragment fn fs_main(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> { return flame(in, front, false); }
@fragment fn fs_main_srgb(in: VsOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
    return flame(in, front, true);
}
