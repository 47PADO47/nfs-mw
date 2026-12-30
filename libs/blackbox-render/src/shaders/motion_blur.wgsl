// Velocity motion blur. Half the output size does the work; the full-size picture keeps every pixel that stands still.
//
//   fs_velocity   per pixel: how far it moves on screen during the exposure (half-size pixels), and its distance
//   fs_tile       the longest movement of a block of pixels
//   fs_neighbour  the longest movement of a tile and the ones around it
//   fs_gather     the light along that movement, weighted by distance and movement so that a sharp thing in front
//                 neither smears nor takes colour from what passes behind it
//   fs_composite  the result over the full-size picture
//
// Tile and gather steps after McGuire et al. 2012 and Guertin et al. 2014; written independently.

struct Blur {
    current: mat4x4<f32>,
    previous: mat4x4<f32>,
    // Clip position (depth 0) to last frame's clip position had the camera only turned.
    turned: mat4x4<f32>,
    // Clip position to last frame's clip position of a point fixed to the player's car.
    with_car: mat4x4<f32>,
    // Clip position to the car's own axes.
    in_car: mat4x4<f32>,
    // Half the car's size, w = 1 when there is one.
    car: vec4<f32>,
    // x = exposure over the frame's time, y = share of camera turns, z = still zone, w = longest blur (half-size pixels)
    shape: vec4<f32>,
    // near plane, vertical projection scale in pixels, velocity image size
    lens: vec4<f32>,
};

@group(0) @binding(0) var<uniform> blur: Blur;
@group(0) @binding(1) var samp: sampler;
@group(0) @binding(2) var image_a: texture_2d<f32>;
@group(0) @binding(3) var image_b: texture_2d<f32>;
@group(0) @binding(4) var image_c: texture_2d<f32>;
@group(0) @binding(5) var depths: texture_depth_2d;

struct VsOut {
    @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) index: u32) -> VsOut {
    let p = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    var out: VsOut;
    out.clip = vec4<f32>(p * 2.0 - 1.0, 0.0, 1.0);
    out.uv = vec2<f32>(p.x, 1.0 - p.y);
    return out;
}

const FAR: f32 = 60000.0;

fn screen(clip: vec4<f32>) -> vec2<f32> {
    return clip.xy / max(clip.w, 1e-6);
}

// image_a = motion vectors (last minus current, normalised device coordinates).
@fragment
fn fs_velocity(in: VsOut) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(image_a));
    let centre = vec2<i32>(in.uv * vec2<f32>(size));
    // The nearest surface around the pixel speaks for it: a sharp thing keeps a sharp rim after upscaling. The upscaler
    // spreads an edge over more than one pixel, so a near thing that rushes past also speaks for the ring beyond:
    // otherwise its outline stays behind as a thin sharp line. A still thing does not, that would be a halo.
    var texel = clamp(centre, vec2<i32>(0), size - 1);
    var depth = textureLoad(depths, texel, 0);
    var motion = textureLoad(image_a, texel, 0).xy;
    let behind = length(motion);
    var offsets = array<vec2<i32>, 12>(
        vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1),
        vec2<i32>(1, 1), vec2<i32>(-1, 1), vec2<i32>(1, -1), vec2<i32>(-1, -1),
        vec2<i32>(2, 0), vec2<i32>(-2, 0), vec2<i32>(0, 2), vec2<i32>(0, -2),
    );
    for (var i = 0; i < 12; i++) {
        let other = clamp(centre + offsets[i], vec2<i32>(0), size - 1);
        let d = textureLoad(depths, other, 0);
        if d > depth {
            let theirs = textureLoad(image_a, other, 0).xy;
            if i < 4 || length(theirs) > behind * 1.5 {
                depth = d;
                texel = other;
                motion = theirs;
            }
        }
    }
    let at = (vec2<f32>(texel) + 0.5) / vec2<f32>(size);
    let ndc = vec2<f32>(at.x * 2.0 - 1.0, 1.0 - at.y * 2.0);

    // What only a turning camera would do, and what is left of it. The direction stays the one on screen.
    let turned = blur.turned * vec4<f32>(ndc, 0.0, 1.0);
    if turned.w > 1e-6 {
        let turn = screen(turned) - ndc;
        let kept = length(motion - turn * (1.0 - blur.shape.y));
        motion *= min(1.0, kept / max(length(motion), 1e-6));
    }
    if blur.car.w > 0.5 && depth > 0.0 {
        let local = blur.in_car * vec4<f32>(ndc, depth, 1.0);
        let inside = all(abs(local.xyz / local.w) < blur.car.xyz);
        if inside {
            // On the car the car is what stands still; the road under it is not.
            let fixed = screen(blur.with_car * vec4<f32>(ndc, depth, 1.0)) - ndc;
            let own = textureLoad(image_a, texel, 0).xy - fixed;
            let half = vec2<f32>(textureDimensions(image_a)) * 0.5;
            // The body leans and shakes a little against the rigid box.
            motion *= smoothstep(1.5, 5.0, length(own * half) * 1080.0 / f32(size.y));
        }
    }

    let half_size = floor((in.clip.xy / in.uv) + 0.5);
    var along = motion * vec2<f32>(0.5, -0.5) * half_size * blur.shape.x;
    let long = length(along);
    let wanted = min(max(long - blur.shape.z, 0.0) + blur.shape.z * smoothstep(blur.shape.z, blur.shape.z * 3.0, long), blur.shape.w);
    along *= wanted / max(long, 1e-6);
    var distance = FAR;
    if depth > 0.0 {
        distance = min(FAR, blur.lens.x / depth);
    }
    return vec4<f32>(along, distance, 1.0);
}


// The streak geometry already includes its own shutter. A jet follows the exhaust, with a little
// of the car's travel left in the gas. Write only to the blur's own velocity image.
struct Emitter {
    @builtin(position) clip: vec4<f32>,
    @location(0) offset: vec2<f32>,
    @location(1) velocity: vec2<f32>,
    @location(2) jet: f32,
    @location(3) alpha: f32,
};

@vertex
fn vs_emitter(@location(0) position: vec3<f32>, @location(1) colour: vec4<f32>,
              @location(2) uv: vec2<f32>, @location(3) detail: vec2<f32>) -> Emitter {
    let point = vec4<f32>(position, 1.0);
    let clip = blur.current * point;
    var out: Emitter;
    out.clip = clip;
    out.offset = uv * 2.0 - 1.0;
    out.velocity = vec2<f32>(0.0);
    out.jet = detail.x;
    out.alpha = colour.a;
    if detail.x > 0.0 {
        let scale = blur.lens.y / blur.lens.zw;
        out.clip = clip + vec4<f32>(out.offset * detail.x * scale, 0.0, 0.0);
        let attached = blur.with_car * clip;
        let stationary = blur.previous * point;
        if min(attached.w, stationary.w) > 0.0 {
            let previous = mix(screen(attached), screen(stationary), 0.14 * detail.y);
            let pixels = (previous - screen(clip)) * vec2<f32>(0.5, -0.5) * blur.lens.zw * blur.shape.x;
            let cap = blur.lens.w * 0.005;
            out.velocity = pixels * min(1.0, cap / max(length(pixels), 1e-5));
        }
    }
    return out;
}

@fragment
fn fs_emitter(in: Emitter) -> @location(0) vec4<f32> {
    let size = vec2<i32>(textureDimensions(depths));
    let texel = vec2<i32>(in.clip.xy / blur.lens.zw * vec2<f32>(size));
    let depth = textureLoad(depths, clamp(texel, vec2<i32>(0), size - 1), 0);
    // Only thin streaks own the exposure. A broad translucent ribbon would freeze the road
    // under its whole width. Recover its half-width in metres from the across-strip gradient.
    let across = length(vec2<f32>(dpdx(in.offset.x), dpdy(in.offset.x)));
    let half_width = 2.0 / max(in.clip.w * blur.lens.y * across, 1e-6);
    if in.jet == 0.0 && half_width > 0.025 { discard; }
    if in.clip.z < depth || in.alpha < 0.01 { discard; }
    if in.jet > 0.0 && dot(in.offset, in.offset) > 1.0 { discard; }
    // Ignore the dim outer skirt of the streak (effects.wgsl).
    if in.jet == 0.0 && in.alpha * exp(-8.0 * in.offset.x * in.offset.x - 1.5 * (in.offset.y + 1.0)) < 0.006 {
        discard;
    }
    // Zero marks a finished streak; negative marks gas that may blur only within its own footprint.
    return vec4<f32>(in.velocity, blur.lens.x / max(in.clip.z, 1e-6), select(0.0, -1.0, in.jet > 0.0));
}

fn longest(origin: vec2<i32>, count: i32) -> vec4<f32> {
    let last = vec2<i32>(textureDimensions(image_a)) - 1;
    var best = vec2<f32>(0.0);
    var most = -1.0;
    for (var y = 0; y < count; y++) {
        for (var x = 0; x < count; x++) {
            let v = textureLoad(image_a, clamp(origin + vec2<i32>(x, y), vec2<i32>(0), last), 0).xy;
            let l = dot(v, v);
            if l > most {
                most = l;
                best = v;
            }
        }
    }
    return vec4<f32>(best, 0.0, 1.0);
}

@fragment
fn fs_tile_eight(in: VsOut) -> @location(0) vec4<f32> {
    return longest(vec2<i32>(in.clip.xy) * 8, 8);
}

@fragment
fn fs_tile_four(in: VsOut) -> @location(0) vec4<f32> {
    return longest(vec2<i32>(in.clip.xy) * 4, 4);
}

@fragment
fn fs_neighbour(in: VsOut) -> @location(0) vec4<f32> {
    return longest(vec2<i32>(in.clip.xy) - 1, 3);
}

// Interleaved gradient noise (Jimenez 2014).
fn noise(p: vec2<f32>) -> f32 {
    return fract(52.9829189 * fract(dot(p, vec2<f32>(0.06711056, 0.00583715))));
}

// Lamps keep their streak, a single glittering pixel does not become a line.
const KNEE: f32 = 12.0;
fn squeeze(c: vec3<f32>) -> vec3<f32> {
    return c / (1.0 + max(c.r, max(c.g, c.b)) / KNEE);
}
fn stretch(c: vec3<f32>) -> vec3<f32> {
    return c / max(1.0 - max(c.r, max(c.g, c.b)) / KNEE, 0.01);
}

// Whether a blur of half-length `reach` covers a point `away` pixels off.
fn covers(away: f32, reach: f32) -> f32 {
    return saturate(reach - away + 1.0) * step(0.25, reach);
}

const TILE: f32 = 32.0;

// image_a = the picture, image_b = velocity and distance, image_c = longest movement per tile.
@fragment
fn fs_gather(in: VsOut) -> @location(0) vec4<f32> {
    let pixel = vec2<i32>(in.clip.xy);
    let size = vec2<i32>(textureDimensions(image_b));
    let grain = noise(in.clip.xy);
    // Neighbouring tiles blend in a dither instead of a straight edge.
    let wobble = (vec2<f32>(noise(in.clip.yx + 17.0), noise(in.clip.xy + 43.0)) - 0.5) * TILE * 0.5;
    let tiles = vec2<i32>(textureDimensions(image_c));
    let tile = clamp(vec2<i32>((in.clip.xy + wobble) / TILE), vec2<i32>(0), tiles - 1);
    let widest = textureLoad(image_c, tile, 0).xy;
    let span = length(widest);
    if span < 0.75 {
        return vec4<f32>(0.0);
    }
    let here = textureLoad(image_b, pixel, 0);
    let own = length(here.xy);
    if here.w == 0.0 { return vec4<f32>(0.0); }
    // A jet samples only other gas along its own short path, never across the bumper or along
    // the fastest background motion in its tile. Streaks cannot be carried away by the road.
    if here.w < 0.0 {
        if own < 0.5 { return vec4<f32>(0.0); }
        var gas = vec3<f32>(0.0);
        var count = 0.0;
        for (var i = -2; i <= 2; i++) {
            let at = clamp(in.clip.xy + here.xy * f32(i) * 0.25, vec2<f32>(0.5), vec2<f32>(size) - 0.5);
            if textureLoad(image_b, vec2<i32>(at), 0).w < 0.0 {
                gas += squeeze(textureSampleLevel(image_a, samp, at / vec2<f32>(size), 0.0).rgb);
                count += 1.0;
            }
        }
        let mix_in = 0.65 * smoothstep(0.5, 2.0, own);
        return vec4<f32>(gas / max(count, 1.0) * mix_in, mix_in);
    }
    let taps = i32(clamp(ceil(span / 2.5), 5.0, 20.0));
    let texel = 1.0 / vec2<f32>(size);

    var sum = vec3<f32>(0.0);
    var weight = 0.0;
    var over = 0.0;
    for (var i = 0; i < taps; i++) {
        let t = (f32(i) + grain) / f32(taps) - 0.5;
        // Every other step follows the pixel's own way, which matters where two movements meet.
        var way = widest;
        if (i & 1) == 1 && own > 0.75 {
            way = here.xy;
        }
        let away = way * t;
        let far = length(away);
        let at = clamp(in.clip.xy + away, vec2<f32>(0.5), vec2<f32>(size) - 0.5);
        let there = textureLoad(image_b, vec2<i32>(at), 0);
        if there.w <= 0.0 { continue; }
        let slack = 0.08 * min(here.z, there.z) + 0.02;
        let front = saturate(1.0 - (there.z - here.z) / slack);
        let behind = saturate(1.0 - (here.z - there.z) / slack);
        let theirs = length(there.xy);
        // A movement across the line does not reach along it.
        let along = abs(dot(there.xy, way)) / max(theirs * length(way), 1e-4);
        let lands = front * covers(far, theirs * 0.5) * along;
        // What stands still well behind a passing leaf or post shows through it. Something still at the same distance, like
        // the car over the road beside it, does not.
        let beyond = saturate((there.z - here.z) / slack - 1.0);
        let shows = behind * covers(far, own * 0.5) * max(saturate(theirs * 2.0), beyond);
        let w = lands + shows;
        sum += w * squeeze(textureSampleLevel(image_a, samp, at * texel, 0.0).rgb);
        weight += w;
        over += lands;
    }
    let moving = smoothstep(0.5, 2.0, own);
    let share = max(moving, saturate(over / f32(taps))) * step(1e-3, weight);
    return vec4<f32>(sum / max(weight, 1e-3) * share, share);
}

// image_a = the picture, image_b = the gathered light times its share, with the share in alpha.
@fragment
fn fs_composite(in: VsOut) -> @location(0) vec4<f32> {
    let sharp = textureLoad(image_a, vec2<i32>(in.clip.xy), 0);
    let near = textureSampleLevel(image_b, samp, in.uv, 0.0).a;
    if near < 0.004 {
        return sharp;
    }
    // The dither of the gather evens out over three pixels. What stands still keeps its rim: it takes no share from them.
    let wide = 0.8 / vec2<f32>(textureDimensions(image_b));
    var light = textureSampleLevel(image_b, samp, in.uv + wide, 0.0);
    light += textureSampleLevel(image_b, samp, in.uv - wide, 0.0);
    light += textureSampleLevel(image_b, samp, in.uv + vec2<f32>(wide.x, -wide.y), 0.0);
    light += textureSampleLevel(image_b, samp, in.uv - vec2<f32>(wide.x, -wide.y), 0.0);
    light *= 0.25;
    light *= min(1.0, near * 2.0 / max(light.a, 1e-4));
    let mixed = squeeze(sharp.rgb) * (1.0 - light.a) + light.rgb;
    return vec4<f32>(stretch(mixed), sharp.a);
}
