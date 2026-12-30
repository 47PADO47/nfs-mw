// Independent analytic atmosphere and shallow cloud volume. See docs/enhanced-sky.md.
// All distances in the cloud integration are kilometres; the scene is Z-up.
struct Globals {
    view_proj: mat4x4<f32>, camera_pos: vec4<f32>, light_dir: vec4<f32>,
    fog_color: vec4<f32>, fog_range: vec4<f32>, scatter_rayleigh: vec4<f32>,
    scatter_mie: vec4<f32>, to_sun: vec4<f32>, surface_ambient: vec4<f32>, surface_diffuse: vec4<f32>,
    camera_right: vec4<f32>, clip_plane: vec4<f32>, water: vec4<f32>, air: vec4<f32>,
};
// `pano.x` is 1 when the clouds come from the panorama (docs/modding/sky-variants.md): two domes, blended by `pano.y`, each turned
// by `pano.z` and `pano.w` turns and lit by `tint_a.rgb` and `tint_b.rgb`; the alpha of the tints is the cover gain.
// `moon_pic.x` is 1 when the moon is a picture of half the width `moon_pic.y` radians, `moon_pic.z` bright.
struct Material {
    intensity: vec4<f32>, options: vec4<f32>, appearance: vec4<f32>, celestial: vec4<f32>, moon: vec4<f32>,
    pano: vec4<f32>, tint_a: vec4<f32>, tint_b: vec4<f32>, moon_pic: vec4<f32>, lightning: vec4<f32>,
    city: vec4<f32>,
};
@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var pano_a: texture_2d<f32>;
@group(1) @binding(1) var pano_b: texture_2d<f32>;
@group(1) @binding(8) var moon_picture: texture_2d<f32>;
@group(1) @binding(3) var<uniform> material: Material;
@group(1) @binding(4) var cloud_noise: texture_3d<f32>;
@group(1) @binding(5) var cloud_sampler: sampler;
@group(1) @binding(6) var cloud_detail: texture_3d<f32>;
@group(1) @binding(7) var cloud_weather: texture_3d<f32>;
@group(2) @binding(0) var cloud_map: texture_2d<f32>;
@group(2) @binding(1) var cloud_map_sampler: sampler;

struct Input {
    @location(0) position: vec3<f32>,
};
// instance input: begin
// The per-instance model matrix, one column per attribute. A renderer with an instance store replaces this block
// (see `instance_view.rs`): the instance then carries a slot at location 4 and the matrix is read from the store.
struct InstanceIn {
    @location(4) model_0: vec4<f32>, @location(5) model_1: vec4<f32>,
    @location(6) model_2: vec4<f32>, @location(7) model_3: vec4<f32>,
    @location(12) shadow_flags: vec4<f32>,
};
fn instance_model(i: InstanceIn) -> mat4x4<f32> { return mat4x4<f32>(i.model_0, i.model_1, i.model_2, i.model_3); }
fn instance_receives_shadow(i: InstanceIn) -> u32 { return u32(i.shadow_flags.x); }
// instance input: end
struct Output {
    @builtin(position) clip: vec4<f32>,
    @location(0) direction: vec3<f32>,
};

@vertex fn vs_main(v: Input, placed: InstanceIn) -> Output {
    let model = instance_model(placed);
    let world = model * vec4(v.position, 1.0);
    var out: Output;
    out.clip = globals.view_proj * world;
    out.direction = world.xyz - globals.camera_pos.xyz;
    // Projected sky placement mirrors Z and can carry its own vertical offset.
    // Recover the unmirrored direction without turning that offset into parallax.
    if model[2].z < 0.0 {
        out.direction = vec3(world.xy-model[3].xy, model[3].z-world.z);
    }
    return out;
}

fn sun_direction() -> vec3<f32> {
    if material.celestial.w > 0.5 { return normalize(material.celestial.xyz); }
    if length(globals.to_sun.xyz) > 0.01 { return normalize(globals.to_sun.xyz); }
    return normalize(-globals.light_dir.xyz);
}

fn sun_colour(sun: vec3<f32>) -> vec3<f32> {
    // Longer air path reddens low sunlight. Match the same sun used by scene lighting.
    let air = 1.0 / max(sun.z + 0.12, 0.12);
    let low_sun = 1.0 - smoothstep(0.13, 0.42, sun.z);
    return exp(-vec3(0.035, 0.075, 0.15) * air) * pow(vec3(1.12, 0.72, 0.43), vec3(low_sun * material.appearance.w));
}

fn sky_linear(colour: vec3<f32>) -> vec3<f32> {
    let c = max(colour, vec3(0.0));
    return select(pow((c+0.055)/1.055, vec3(2.4)), c/12.92, c <= vec3(0.04045));
}

fn sky_encoded(colour: vec3<f32>) -> vec3<f32> {
    let c = max(colour, vec3(0.0));
    return select(1.055*pow(c, vec3(1.0/2.4))-0.055, c*12.92, c <= vec3(0.0031308));
}

fn fog_colour() -> vec3<f32> {
    return mix(sky_linear(globals.fog_color.rgb), vec3(0.042, 0.052, 0.070), material.moon.w);
}

// How much of the clear day sky is haze, and how much brighter that makes it.
const DAY_HAZE = 0.55;
const HAZE_LIGHT = 1.3;

fn atmosphere(ray: vec3<f32>, sun: vec3<f32>, coverage: f32) -> vec3<f32> {
    let horizon = pow(1.0 - max(ray.z, 0.0), 5.0);
    // Keep the horizon and atmospheric fog when the entire daylight contribution vanishes.
    let night_horizon = vec3(0.042, 0.052, 0.070);
    let fog = fog_colour();
    let fog_amount = 1.0 - smoothstep(-0.12, 0.03, ray.z);
    let cycle_night = mix(vec3(0.023, 0.035, 0.060), night_horizon, horizon);
    let night_sky = mix(vec3(0.008, 0.013, 0.027), cycle_night, material.celestial.w);
    let daylight = smoothstep(-0.12, 0.18, sun.z);
    if daylight <= 0.0 { return mix(night_sky, fog, fog_amount); }
    let mu = clamp(dot(ray, sun), -1.0, 1.0);
    let dusk = 1.0 - smoothstep(0.13, 0.42, sun.z);
    let air = 1.0 / max(ray.z + 0.16, 0.16);
    let extinction = exp(-vec3(0.045, 0.10, 0.22) * air);
    let rayleigh = 0.75 * (1.0 + mu * mu);
    let clean_air = vec3(0.24, 0.42, 0.72) * (vec3(1.0) - extinction) * vec3(4.8, 3.6, 2.5) * rayleigh;
    // The authored day is hazy: its sky has 1.5 times as much blue as red light, clean air alone gives 5 to 7 times.
    // Haze also scatters more light. It goes as the sun gets low, and an overcast keeps its brightness.
    let haze = dot(clean_air, vec3(0.24, 0.56, 0.20)) * vec3(0.77, 1.10, 0.995);
    let day = 1.0 - dusk;
    let sky = mix(clean_air, haze, DAY_HAZE * day) * mix(1.0, HAZE_LIGHT, day * (1.0 - coverage));
    let sunward = smoothstep(-0.35, 0.85, dot(normalize(vec3(ray.xy, 0.001)), normalize(vec3(sun.xy, 0.001))));
    let warm_horizon = mix(fog, vec3(0.82, 0.30, 0.09), clamp(dusk * mix(0.30, 0.85, sunward) * material.appearance.w, 0.0, 1.0));
    var colour = mix(sky, warm_horizon, horizon * 0.85);
    // A forward-scattering haze halo, separate from the solar disk.
    let mie = 0.035 * (1.0 - 0.76 * 0.76) / pow(max(1.0 + 0.76 * 0.76 - 1.52 * mu, 0.01), 1.5);
    colour += sun_colour(sun) * mie * (0.4 + 0.6 * horizon);
    colour = mix(colour, vec3(dot(colour, vec3(0.24, 0.56, 0.20))) * vec3(0.90, 0.97, 1.05), coverage * 0.55);
    return mix(mix(night_sky, colour, daylight), fog, fog_amount);
}

// A full overcast has a high grey layer behind its clouds, so no blue shows where the cloud map is thin.
fn closed(coverage: f32) -> f32 { return smoothstep(0.85, 1.0, coverage); }

fn closed_sky(open: vec3<f32>, ray: vec3<f32>, coverage: f32) -> vec3<f32> {
    let grey = dot(open, vec3(0.24, 0.56, 0.20)) * vec3(0.97, 1.0, 1.03);
    return mix(open, grey, closed(coverage) * smoothstep(-0.03, 0.0, ray.z));
}

fn solar_disk(ray: vec3<f32>, sun: vec3<f32>) -> vec3<f32> {
    if sun.z <= -0.12 || material.appearance.y <= 0.0 { return vec3(0.0); }
    let mu = clamp(dot(ray, sun), -1.0, 1.0);
    // Baseline 0.53 degree disk; default size 2 gives a more readable 1.06 degrees.
    let radius = 0.00465 * material.appearance.x;
    let angle = acos(clamp(mu, -0.9999999, 0.9999999));
    let pixel = max(fwidth(angle), 0.00015);
    let disk = 1.0 - smoothstep(radius - pixel, radius + pixel, angle);
    return sun_colour(sun) * disk * 7.0 * material.appearance.y
        * smoothstep(-0.12, 0.18, sun.z) * smoothstep(-0.12, 0.03, ray.z);
}

fn sky_output(background: vec3<f32>, disk: vec3<f32>) -> vec3<f32> {
    if globals.camera_pos.w > 1.5 { return sky_encoded(background + disk); }
    // Reserve SDR highlight contrast for the solar disk instead of clipping both
    // bright clouds/haze and the disk to the same white. Preserve low/mid tones.
    let peak = max(background.r, max(background.g, background.b));
    var mapped = background;
    if peak > 0.6 {
        let shoulder = 0.6 + 0.3 * (1.0 - exp(-(peak-0.6)/0.3));
        mapped *= shoulder / peak;
    }
    return clamp(sky_encoded(mapped + disk), vec3(0.0), vec3(1.0));
}

// Spend more of the four sunlight samples near the visible cloud boundary.
// The intervals still cover four kilometres, with a matching mip footprint per interval.
const LIGHT_WIDTHS = array<f32, 4>(0.4, 0.7, 1.1, 1.8);

// The GPU comparison test switches to one light march per sample as a reference.
override PAIR_CLOUD_LIGHT: bool = true;

fn cloud_opacity(p: vec3<f32>, coverage: f32, distance_km: f32, step_size: f32) -> f32 {
    let d = density(p, coverage, max(step_size, distance_km * 0.0041));
    if d <= 0.001 { return 0.0; }
    return 1.0 - exp(-d * step_size * 10.0);
}

fn clouds(ray: vec3<f32>, sun: vec3<f32>, coverage: f32) -> vec4<f32> {
    if coverage < 0.005 || ray.z < 0.015 { return vec4(0.0, 0.0, 0.0, 1.0); }
    let origin = vec3(globals.camera_pos.xy * 0.001, clamp(globals.camera_pos.z * 0.001, -0.2, 0.8));
    let entry = (CLOUD_BOTTOM - origin.z) / ray.z;
    let exit = min((CLOUD_BOTTOM + CLOUD_THICKNESS - origin.z) / ray.z, 128.0);
    if exit <= entry { return vec4(0.0, 0.0, 0.0, 1.0); }
    let steps = clamp(ceil((exit-entry)/0.12), 96.0, 384.0);
    let step_size = (exit - entry) / steps;
    // Midpoint quadrature has no screen-space dither lattice. Filter density to
    // the ray segment and angular footprint instead of concealing undersampling.
    var transmittance = 1.0;
    var radiance = vec3(0.0);
    let daylight = smoothstep(-0.12, 0.18, sun.z);
    let sky_fill = mix(vec3(0.48, 0.56, 0.68), vec3(0.48, 0.51, 0.55), coverage);
    var phases = vec4(0.0);
    var sunlight = vec3(0.0);
    if daylight > 0.0 {
        phases = cloud_phases(dot(ray, sun));
        sunlight = sun_colour(sun)*5.0;
    }
    let pair = PAIR_CLOUD_LIGHT && daylight > 0.0;
    let stride = select(1u, 2u, pair);
    for (var i = 0u; i < u32(steps); i += stride) {
        let distance_a = entry + (f32(i) + 0.5) * step_size;
        let a = origin + ray * distance_a;
        let alpha_a = cloud_opacity(a, coverage, distance_a, step_size);
        let after_a = transmittance * (1.0 - alpha_a);
        var alpha_b = 0.0;
        if pair && i + 1u < u32(steps) && after_a >= 0.015 {
            let distance_b = entry + (f32(i) + 1.5) * step_size;
            alpha_b = cloud_opacity(origin + ray * distance_b, coverage, distance_b, step_size);
        }
        // Keep both extinction samples. Sunlight uses a 0.4–1.8 km footprint,
        // coarser than the view steps. Evaluate it at the visible opacity centroid
        // so an empty neighbour cannot displace the light across a cloud edge.
        let weight_b = after_a * alpha_b;
        let weight = transmittance * alpha_a + weight_b;
        if weight > 0.0 && daylight > 0.0 {
            let p = a + ray * (step_size * weight_b / weight);
            var optical_depth = 0.0;
            var start = 0.0;
            for (var light_step = 0u; light_step < 4u; light_step++) {
                let width = LIGHT_WIDTHS[light_step];
                let probe = p + sun * (start + 0.5 * width);
                optical_depth += density(probe, coverage, width) * width;
                start += width;
            }
            let direct = cloud_scattering(optical_depth, phases);
            let height = clamp((p.z-CLOUD_BOTTOM)/CLOUD_THICKNESS, 0.0, 1.0);
            let light = sky_fill * mix(0.3, 0.6, height) + sunlight*direct;
            radiance += weight * light * daylight;
        }
        transmittance = after_a * (1.0 - alpha_b);
        if transmittance < 0.015 { break; }
    }
    // Distant clouds dissolve into the same horizon haze instead of forming a hard ring.
    let visibility = 1.0 - smoothstep(32.0, 128.0, entry);
    return vec4(radiance * visibility, mix(1.0, transmittance, visibility));
}

// One dome: the full width is the circle, the top row the zenith, the bottom row the horizon. `turns` turns it about Z.
fn dome_sample(dome: texture_2d<f32>, ray: vec3<f32>, turns: f32) -> vec4<f32> {
    let rows = f32(textureDimensions(dome).y);
    let u = atan2(ray.y, ray.x) / 6.2831853 + 0.5 + turns;
    let v = clamp(1.0 - asin(clamp(ray.z, 0.0, 1.0)) / 1.5707963, 0.5 / rows, 1.0 - 0.5 / rows);
    return textureSampleLevel(dome, cloud_sampler, vec2(u, v), 0.0);
}

// The clouds of the panorama as the cache stores them: linear radiance and the transmittance of the sky behind.
fn panorama_clouds(ray: vec3<f32>) -> vec4<f32> {
    if ray.z < 0.015 { return vec4(0.0, 0.0, 0.0, 1.0); }
    let a = dome_sample(pano_a, ray, material.pano.z);
    let b = dome_sample(pano_b, ray, material.pano.w);
    let cover_a = clamp(a.a * material.tint_a.a, 0.0, 1.0);
    let cover_b = clamp(b.a * material.tint_b.a, 0.0, 1.0);
    let light_a = sky_linear(a.rgb) * material.tint_a.rgb * cover_a;
    let light_b = sky_linear(b.rgb) * material.tint_b.rgb * cover_b;
    let fade = smoothstep(0.015, 0.05, ray.z);
    let t = material.pano.y;
    return vec4(mix(light_a, light_b, t) * fade, 1.0 - mix(cover_a, cover_b, t) * fade);
}

// The procedural moon's face: darker seas over the bright highlands and a rim that dims towards the edge, a pale grey.
fn moon_hash(c: vec2<i32>) -> f32 {
    var h = bitcast<u32>(c.x) * 1597334677u ^ bitcast<u32>(c.y) * 3812015801u;
    h = (h ^ (h >> 16u)) * 2246822519u;
    return f32((h ^ (h >> 13u)) & 65535u) / 65535.0;
}
fn moon_noise(p: vec2<f32>) -> f32 {
    let i = vec2<i32>(floor(p)); let f = fract(p); let u = f * f * (3.0 - 2.0 * f);
    return mix(mix(moon_hash(i), moon_hash(i + vec2(1, 0)), u.x), mix(moon_hash(i + vec2(0, 1)), moon_hash(i + vec2(1, 1)), u.x), u.y);
}
fn moon_surface(ray: vec3<f32>, moon: vec3<f32>, angle: f32) -> vec3<f32> {
    let up = select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), abs(moon.z) > 0.99);
    let right = normalize(cross(up, moon));
    let q = vec2(dot(ray, right), dot(ray, cross(moon, right))) / 0.011 * 2.0;
    let seas = moon_noise(q * 1.6 + vec2(3.1, 7.7)) * 0.65 + moon_noise(q * 4.0 + vec2(1.3, 2.9)) * 0.35;
    let albedo = mix(1.0, 0.58, smoothstep(0.45, 0.7, seas)) * mix(0.92, 1.0, moon_noise(q * 11.0));
    let limb = mix(0.62, 1.0, sqrt(max(1.0 - pow(angle / 0.011, 2.0), 0.0)));
    // Dim enough that tone mapping and bloom keep the seas instead of a white blur.
    return vec3(0.80, 0.83, 0.88) * albedo * limb * 0.3;
}

// The moon as its picture: a square of half-width `moon_pic.y` radians facing the eye, the disc in its middle.
fn moon_picture_colour(ray: vec3<f32>, moon: vec3<f32>) -> vec3<f32> {
    if dot(ray, moon) <= 0.0 { return vec3(0.0); }
    let up = select(vec3(0.0, 0.0, 1.0), vec3(1.0, 0.0, 0.0), abs(moon.z) > 0.99);
    let right = normalize(cross(up, moon));
    let above = cross(moon, right);
    let q = vec2(dot(ray, right), dot(ray, above)) / material.moon_pic.y;
    if abs(q.x) > 1.0 || abs(q.y) > 1.0 { return vec3(0.0); }
    let pixel = textureSampleLevel(moon_picture, cloud_sampler, vec2(q.x * 0.5 + 0.5, 0.5 - q.y * 0.5), 0.0);
    return sky_linear(pixel.rgb) * pixel.a * material.moon_pic.z * smoothstep(-0.02, 0.04, ray.z);
}

// Lightning inside the cloud: brightest around the strike, broken up by the thickness of the cloud there, and a dim
// light over the rest of the cover. By day the clouds are bright already, and less of it leaves the bolt visible.
fn lightning_glow(ray: vec3<f32>, cover: f32, daylight: f32) -> vec3<f32> {
    let level = material.lightning.w;
    if level <= 0.0 || ray.z < -0.05 { return vec3(0.0); }
    let toward = dot(ray, normalize(vec3(material.lightning.xy, 0.22)));
    let plane = ray.xy / (max(ray.z, 0.0) + 0.18);
    let thick = textureSampleLevel(cloud_noise, cloud_sampler, vec3(plane * 0.22, material.lightning.x), 0.0).r;
    let folds = smoothstep(0.2, 0.8, thick);
    let glow = 0.05 + 0.20 * exp((toward - 1.0) * 5.0) + 0.50 * exp((toward - 1.0) * 26.0) * (1.0 - 0.6 * daylight);
    return vec3(0.55, 0.68, 1.0) * glow * mix(0.35, 1.3, folds) * level * cover;
}

// The lamps of the cities on the clouds and in the air below them: a dull, nearly neutral grey that is strongest low over
// the streets. `city.z` is the level where the camera stands, `city.xy` points at the light further away.
fn city_glow(ray: vec3<f32>, cover: f32) -> vec3<f32> {
    let aside = length(material.city.xy);
    if aside + material.city.z <= 0.0 { return vec3(0.0); }
    let up = max(ray.z, 0.0);
    let plane = ray.xy / (up + 0.18);
    let thick = textureSampleLevel(cloud_noise, cloud_sampler, vec3(plane * 0.16, 0.37), 0.0).r;
    let folds = mix(0.30, 1.55, smoothstep(0.2, 0.8, thick));
    let toward = 0.5 + 0.5 * dot(normalize(vec3(ray.xy, 0.001)).xy, material.city.xy) / max(aside, 1e-4);
    let above = material.city.z * mix(0.22, 1.0, exp(-up * 3.2));
    let beside = aside * toward * toward * toward * exp(-up * 6.0);
    // Clear air shows little of it, and that without folds.
    return vec3(0.0205, 0.0202, 0.0206) * (above + beside) * mix(0.22, folds, cover);
}

@fragment fn fs_main(in: Output) -> @location(0) vec4<f32> {
    let ray = normalize(in.direction);
    let sun = sun_direction();
    let coverage = material.options.w;
    let background = closed_sky(atmosphere(ray, sun, coverage), ray, coverage);
    // The native scene and reflection contracts are display-encoded, including float targets.
    // Integrate radiance in linear light, then encode exactly once at this boundary.
    let uv = vec2(atan2(ray.y, ray.x)/6.2831853+0.5, asin(clamp(ray.z, 0.0, 1.0))/1.5707963);
    var cloud = textureSampleLevel(cloud_map, cloud_map_sampler, uv, 0.0);
    if ray.z < 0.015 { cloud = vec4(0.0, 0.0, 0.0, 1.0); }
    let brightness = material.appearance.z;
    var celestial = vec3(0.0);
    // The veil is exactly zero in full overcast. Keep the derivative in
    // uniform flow, then restrict procedural moon noise to the visible disc.
    if material.moon.w > 0.0 && coverage < 0.95 {
        let moon = normalize(material.moon.xyz);
        let moon_angle = acos(clamp(dot(ray, moon), -0.9999999, 0.9999999));
        let edge = max(fwidth(moon_angle), 0.0001);
        let moon_disk = (1.0 - smoothstep(0.011 - edge, 0.011 + edge, moon_angle)) * smoothstep(-0.02, 0.04, ray.z);
        // Stable direction-space stars; clouds occlude them without screen-space swimming.
        let cell = floor(ray * 700.0);
        let random = fract(sin(dot(cell, vec3(12.9898, 78.233, 39.425))) * 43758.5453);
        let star = smoothstep(0.9985, 0.9998, random) * (1.0 - smoothstep(0.15, 0.5, length(fract(ray*700.0)-vec3(0.5))));
        var moon_colour = vec3(0.0);
        if moon_disk > 0.0 && material.moon_pic.x <= 0.5 {
            moon_colour = moon_surface(ray, moon, moon_angle) * moon_disk;
        }
        // A faint glow around the disc, as moonlight scatters in the air.
        moon_colour += vec3(0.55,0.62,0.78) * 0.03 * exp(-moon_angle / 0.035) * smoothstep(-0.02, 0.04, ray.z);
        if material.moon_pic.x > 0.5 { moon_colour = moon_picture_colour(ray, moon) * 0.9; }
        // An overcast hides the moon and the stars even where the cloud map has a gap.
        let veil = 1.0 - smoothstep(0.55, 0.95, coverage);
        celestial = (moon_colour + vec3(0.35,0.42,0.6)*star) * material.moon.w * cloud.a * veil * smoothstep(0.0, 0.08, ray.z);
    }
    // Down at the horizon the map has no clouds, but an overcast goes on there.
    let cover = max(1.0 - cloud.a, coverage * (1.0 - smoothstep(0.0, 0.08, ray.z)));
    celestial += lightning_glow(ray, cover, smoothstep(-0.12, 0.18, sun.z));
    celestial += city_glow(ray, cover);
    // Fog on the ground hides the horizon, and most of what is overhead.
    let veil = 1.0 - exp(-material.lightning.z * material.lightning.z * 1.6 / max(ray.z, 0.02));
    // The same grey as the surfaces fade to.
    let night_fog = sky_linear(globals.fog_color.rgb * mix(vec3(1.0), vec3(0.30, 0.35, 0.45), material.moon.w));
    let grey = pow(fog_glow(ray), vec3(2.2)) * mix(fog_colour(), night_fog, material.lightning.z) * mix(1.0, 1.25, smoothstep(0.0, 0.8, ray.z));
    let sky = mix((background * cloud.a + cloud.rgb) * brightness, grey, veil);
    let lights = (solar_disk(ray, sun) * cloud.a * brightness * (1.0 - closed(coverage)) + celestial) * (1.0 - veil * 0.8);
    let colour = sky_output(sky, lights);
    return vec4(colour, 1.0);
}

// One shared upper hemisphere, independent of camera direction and output resolution.
// Keep the disk and atmosphere out of this map so they remain sharp in every view.
@vertex fn cache_vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    let p = vec2(f32((index << 1u) & 2u), f32(index & 2u));
    return vec4(p*2.0-1.0, 0.0, 1.0);
}

@fragment fn cache_fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let uv = pixel.xy / vec2(1536.0, 384.0);
    let azimuth = (uv.x-0.5)*6.2831853;
    let elevation = uv.y*1.5707963;
    let ray = vec3(cos(azimuth)*cos(elevation), sin(azimuth)*cos(elevation), sin(elevation));
    if material.pano.x > 0.5 { return panorama_clouds(ray); }
    return clouds(ray, sun_direction(), material.options.w);
}
