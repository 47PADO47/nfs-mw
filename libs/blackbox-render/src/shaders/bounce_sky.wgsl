// Directional sky radiance for bounce-light and path-tracing miss rays (`gpu/bounce/sky.rs`).
// Matches the analytic atmosphere, shared cloud map and ground fog veil of `sky_enhanced.wgsl`, omitting the sharp
// solar disk and point celestial bodies (direct sunlight is traced separately).
@group(0) @binding(6) var sky_clouds: texture_2d<f32>;
@group(0) @binding(7) var sky_sampler: sampler;

const SKY_DAY_HAZE = 0.55;
const SKY_HAZE_LIGHT = 1.3;

fn sky_linear(colour: vec3<f32>) -> vec3<f32> {
    let c = max(colour, vec3<f32>(0.0));
    return select(pow((c + 0.055) / 1.055, vec3<f32>(2.4)), c / 12.92, c <= vec3<f32>(0.04045));
}

fn sky_sun_colour(sun: vec3<f32>, warmth: f32) -> vec3<f32> {
    let air = 1.0 / max(sun.z + 0.12, 0.12);
    let low_sun = 1.0 - smoothstep(0.13, 0.42, sun.z);
    return exp(-vec3<f32>(0.035, 0.075, 0.15) * air) * pow(vec3<f32>(1.12, 0.72, 0.43), vec3<f32>(low_sun * warmth));
}

fn sky_fog_colour(fog_srgb: vec3<f32>, night_amount: f32) -> vec3<f32> {
    return mix(sky_linear(fog_srgb), vec3<f32>(0.042, 0.052, 0.070), night_amount);
}

fn sky_fog_glow(ray: vec3<f32>, sun: vec3<f32>, air_glow: f32) -> vec3<f32> {
    if air_glow < 0.0 {
        return vec3<f32>(1.0) + air_glow * smoothstep(0.0, 0.6, ray.z) * vec3<f32>(1.08, 1.0, 0.86);
    }
    let towards = max(dot(ray, sun), 0.0);
    let soft = towards * towards * towards;
    return vec3<f32>(1.0) + air_glow * soft * (0.35 + 0.65 * soft * soft) * vec3<f32>(1.0, 0.86, 0.62);
}

fn sky_atmosphere(
    ray: vec3<f32>,
    sun: vec3<f32>,
    coverage: f32,
    warmth: f32,
    fog_srgb: vec3<f32>,
    night_amount: f32,
    has_celestial: f32,
) -> vec3<f32> {
    let horizon = pow(max(1.0 - max(ray.z, 0.0), 0.0), 5.0);
    let night_horizon = vec3<f32>(0.042, 0.052, 0.070);
    let fog = sky_fog_colour(fog_srgb, night_amount);
    let fog_amount = 1.0 - smoothstep(-0.12, 0.03, ray.z);
    let cycle_night = mix(vec3<f32>(0.023, 0.035, 0.060), night_horizon, horizon);
    let night_sky = mix(vec3<f32>(0.008, 0.013, 0.027), cycle_night, has_celestial);
    let daylight = smoothstep(-0.12, 0.18, sun.z);
    if daylight <= 0.0 { return mix(night_sky, fog, fog_amount); }
    let mu = clamp(dot(ray, sun), -1.0, 1.0);
    let dusk = 1.0 - smoothstep(0.13, 0.42, sun.z);
    let air = 1.0 / max(ray.z + 0.16, 0.16);
    let extinction = exp(-vec3<f32>(0.045, 0.10, 0.22) * air);
    let rayleigh = 0.75 * (1.0 + mu * mu);
    let clean_air = vec3<f32>(0.24, 0.42, 0.72) * (vec3<f32>(1.0) - extinction) * vec3<f32>(4.8, 3.6, 2.5) * rayleigh;
    let haze = dot(clean_air, vec3<f32>(0.24, 0.56, 0.20)) * vec3<f32>(0.77, 1.10, 0.995);
    let day = 1.0 - dusk;
    let sky = mix(clean_air, haze, SKY_DAY_HAZE * day) * mix(1.0, SKY_HAZE_LIGHT, day * (1.0 - coverage));
    let sunward = smoothstep(-0.35, 0.85, dot(normalize(vec3<f32>(ray.xy, 0.001)), normalize(vec3<f32>(sun.xy, 0.001))));
    let warm_horizon = mix(fog, vec3<f32>(0.82, 0.30, 0.09), clamp(dusk * mix(0.30, 0.85, sunward) * warmth, 0.0, 1.0));
    var colour = mix(sky, warm_horizon, horizon * 0.85);
    let mie = 0.035 * (1.0 - 0.76 * 0.76) / pow(max(1.0 + 0.76 * 0.76 - 1.52 * mu, 0.01), 1.5);
    colour += sky_sun_colour(sun, warmth) * mie * (0.4 + 0.6 * horizon);
    colour = mix(colour, vec3<f32>(dot(colour, vec3<f32>(0.24, 0.56, 0.20))) * vec3<f32>(0.90, 0.97, 1.05), coverage * 0.55);
    return mix(mix(night_sky, colour, daylight), fog, fog_amount);
}

fn sky_closed(open: vec3<f32>, ray: vec3<f32>, coverage: f32) -> vec3<f32> {
    let grey = dot(open, vec3<f32>(0.24, 0.56, 0.20)) * vec3<f32>(0.97, 1.0, 1.03);
    return mix(open, grey, smoothstep(0.85, 1.0, coverage) * smoothstep(-0.03, 0.0, ray.z));
}

// Linear radiance of the rendered sky along `ray` (`ray.z >= 0`), without the solar disk.
fn raw_sky(ray: vec3<f32>) -> vec3<f32> {
    let sun = bounce.sky_sun.xyz;
    let has_celestial = bounce.sky_sun.w;
    let fog_srgb = bounce.sky_fog.rgb;
    let ground_fog = bounce.sky_fog.w;
    let coverage = bounce.sky_params.x;
    let warmth = bounce.sky_params.y;
    let brightness = bounce.sky_params.z;
    let night_amount = bounce.sky_params.w;
    let background = sky_closed(
        sky_atmosphere(ray, sun, coverage, warmth, fog_srgb, night_amount, has_celestial),
        ray,
        coverage,
    );
    var cloud = vec4<f32>(0.0, 0.0, 0.0, 1.0);
    if bounce.sky_flags.y > 0.5 && ray.z >= 0.015 {
        let uv = vec2<f32>(atan2(ray.y, ray.x) / 6.2831853 + 0.5, asin(clamp(ray.z, 0.0, 1.0)) / 1.5707963);
        cloud = textureSampleLevel(sky_clouds, sky_sampler, uv, 0.0);
    }
    let veil = 1.0 - exp(-ground_fog * ground_fog * 1.6 / max(ray.z, 0.02));
    let fog_lin = sky_fog_colour(fog_srgb, night_amount);
    let night_fog = sky_linear(fog_srgb * mix(vec3<f32>(1.0), vec3<f32>(0.30, 0.35, 0.45), night_amount));
    let glow = pow(max(sky_fog_glow(ray, sun, bounce.sky_flags.z), vec3<f32>(0.0)), vec3<f32>(2.2));
    let grey = glow * mix(fog_lin, night_fog, ground_fog) * mix(1.0, 1.25, smoothstep(0.0, 0.8, ray.z));
    return max(mix((background * cloud.a + cloud.rgb) * brightness, grey, veil), vec3<f32>(0.0));
}
