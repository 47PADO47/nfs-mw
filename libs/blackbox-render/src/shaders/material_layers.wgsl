// Independent coated dielectric/conductor models; see custom-car-materials.md.
@group(2) @binding(9) var linear_environment: texture_cube<f32>;
@group(2) @binding(12) var environment_dfg: texture_2d<f32>;

// Open up darker red lens detail at night without lighting white reflectors or clear reverse glass.
fn lens_weight(tex: vec3<f32>, red: f32, strength: f32, night: f32) -> f32 {
    let day = strength * smoothstep(0.04, 0.30, tex.r - tex.g);
    let lens = smoothstep(0.04, 0.30, tex.r - max(tex.g, tex.b)) * smoothstep(0.09, 0.59, red);
    return mix(day, lens, night);
}

// A shielded strip above the printed face. Keep the ink dark and let brighter scene light win.
fn panel_light(albedo: vec3<f32>, uv: vec2<f32>, night: f32) -> vec3<f32> {
    let across = abs(fract(uv.x) * 2.0 - 1.0);
    let falloff = mix(0.67, 0.43, smoothstep(0.0, 1.0, fract(uv.y))) * (1.0 - 0.12 * across * across);
    return albedo * vec3<f32>(1.0, 0.96, 0.88) * (falloff * saturate(night));
}

fn layer_environment(direction: vec3<f32>, roughness: f32, sharp: vec3<f32>) -> vec3<f32> {
    if textureNumLevels(linear_environment) <= 1u { return paint_linear(sharp); }
    let level = roughness * f32(textureNumLevels(linear_environment) - 1u);
    let filtered = pow(env_scale, vec3(2.2)) * textureSampleLevel(linear_environment, env_sampler, direction, level).rgb;
    return mix(paint_linear(sharp), filtered, smoothstep(0.08, 0.32, roughness));
}

// Specular split sum. The table integrates masking and Fresnel over the whole
// lobe, including the loss of grazing reflections on rough surfaces.
fn layer_reflectance(f0: vec3<f32>, nv: f32, roughness: f32) -> vec3<f32> {
    let size = vec2<f32>(textureDimensions(environment_dfg));
    let uv = (vec2(sqrt(nv), roughness) * (size - 1.0) + 0.5) / size;
    let dfg = textureSampleLevel(environment_dfg, env_sampler, uv, 0.0).rg;
    return f0 * dfg.x + dfg.y;
}

// Four neighbouring lattice samples, one XY face of a volume of metallic pigment.
fn flake_samples(seeds: vec4<u32>) -> vec4<f32> {
    var h = (seeds ^ (seeds >> vec4<u32>(16u))) * 2246822519u;
    h ^= h >> vec4<u32>(13u);
    return vec4<f32>(h & vec4<u32>(65535u)) / 32767.5 - 1.0;
}

const FLAKE_AXIS = vec3<u32>(1597334677u, 3812015801u, 2798796415u);
const FLAKE_FACE = vec4<u32>(0u, 1597334677u, 3812015801u, 1114383182u);

// Interpolating a full volume avoids the periodic bands left by slicing layers of isolated dots.
fn flake_variation(local: vec3<f32>) -> f32 {
    let cells = local * 640.0;
    let footprint = max(length(dpdx(cells)), length(dpdy(cells)));
    let resolved = 1.0 - smoothstep(0.25, 1.15, footprint);
    if resolved <= 0.0 { return 1.0; }
    let index = bitcast<vec3<u32>>(vec3<i32>(floor(cells))) * FLAKE_AXIS;
    let xy = vec4<u32>(index.x + index.y + index.z) + FLAKE_FACE;
    let t = fract(cells);
    let w = t * t * (3.0 - 2.0 * t);
    let face = mix(flake_samples(xy), flake_samples(xy + vec4<u32>(FLAKE_AXIS.z)), w.z);
    let rows = mix(face.xz, face.yw, w.x);
    let noise = mix(rows.x, rows.y, w.y);
    return 1.0 + 0.65 * resolved * noise * abs(noise);
}

// Printed artwork is already composited in RGB. Its independent coverage only changes the finish.
fn covered_surface(film: f32) -> vec4<f32> {
    let base = material.surface;
    if material.overlay.w < 0.5 || film <= 0.0 { return base; }
    let kind = select(base.w, material.overlay.w, film >= 0.5);
    return vec4<f32>(mix(base.xy, material.overlay.xy, film), base.z, kind);
}

fn covered_diffuse(ramp: vec4<f32>, film: f32) -> vec4<f32> {
    if material.overlay.w < 0.5 || shadow_data.environment.w <= 0.5 { return ramp; }
    return mix(ramp, vec4<f32>(1.0), film);
}

fn coat_spread(surface: vec4<f32>, variance: f32) -> f32 {
    var width = 0.12;
    if surface.w == 2.0 && surface.x >= 0.39 { width = surface.x * 0.69; }
    return sqrt(width * width + variance);
}

// Resolve a small field of flake orientations in part space. Project its slope onto the
// panel tangent plane using the screen differential frame. The gloss coat stays smooth.
fn oriented_glints(local: vec3<f32>, world: vec3<f32>, n: vec3<f32>, v: vec3<f32>, sun: vec3<f32>) -> f32 {
    let cell = local * 445.0;
    let dx = dpdx(world);
    let dy = dpdy(world);
    let sx = dpdx(cell);
    let sy = dpdy(cell);
    let weight = 1.0 - smoothstep(0.22, 1.20, max(length(sx), length(sy)));
    if weight <= 0.0 { return 1.0; }
    let index = bitcast<vec3<u32>>(vec3<i32>(floor(cell))) * FLAKE_AXIS;
    let seed = index.x + index.y + index.z;
    let tilt = flake_samples(vec4<u32>(seed) + FLAKE_FACE);
    let rx = cross(dy, n);
    let ry = cross(n, dx);
    let area = dot(dx, rx);
    if abs(area) < 1e-12 { return 1.0; }
    let slope = (rx * dot(tilt.xyz, sx) + ry * dot(tilt.xyz, sy)) / (445.0 * area);
    let h = normalize(v + sun);
    let facet = normalize(n + clamp(slope, vec3(-1.0), vec3(1.0)) * 0.19);
    let flash = pow(saturate(dot(facet, h)), 160.0);
    // Taper cell boundaries and unresolved facets to avoid hard sparkles on camera moves.
    let edge = abs(fract(cell) - vec3(0.5));
    let coverage = 1.0 - smoothstep(0.29, 0.50, max(edge.x, max(edge.y, edge.z)));
    return 1.0 + weight * coverage * (2.1 * flash - 0.28 + 0.27 * tilt.w);
}

fn layered_material(n: vec3<f32>, base_nv: f32, v: vec3<f32>, sun: vec3<f32>, base: vec3<f32>,
    albedo: vec3<f32>, opacity: f32, visibility: f32, occlusion: f32, specular_ao: f32,
    local: vec3<f32>, sharp: vec3<f32>, world: vec3<f32>, coat_ray: vec3<f32>, coat_width: f32, surface: vec4<f32>) -> vec4<f32> {
    // Every environment term below scales with this; highlights do not.
    let intensity = surface.z * specular_ao;
    let kind = u32(surface.w + 0.1);
    if kind == 10u { return vec4<f32>(base, opacity); }
    let roughness = surface.x;
    let nv = saturate(dot(n, v));
    var reflected = reflect(-v, n);
    if material.lighting.x < 0.5 { reflected = probe_direction(world, reflected, roughness); }
    var variation = 1.0;
    if kind == 3u {
        variation = flake_variation(local);
        if material.overlay.z > 0.5 {
            variation = oriented_glints(local,world,n,v,sun) * mix(1.0,variation,0.44);
        }
    }
    var environment = layer_environment(reflected, roughness, sharp);
    if roughness < 0.4 && kind != 6u {
        let screen = hybrid_environment(world, n, reflected, paint_encoded(environment));
        environment = mix(environment, paint_linear(screen), 1.0 - smoothstep(0.15, 0.4, roughness));
    }
    var coat = 0.0;
    if shadow_data.options.w > 0.5 { coat = surface.y; }
    var f0 = vec3<f32>(mix(0.04, 0.015, coat));
    var body = paint_linear(base);
    if kind == 5u || kind == 11u {
        // Body chrome uses the composited paint/vinyl colour with stronger conductor tint.
        // Bare metal keeps its authored neutral response and has no diffuse paint layer.
        let tint = select(0.35, 0.60, kind == 11u);
        f0 = clamp(mix(vec3<f32>(0.65), paint_linear(albedo), tint), vec3<f32>(0.06), vec3<f32>(0.95));
        body = vec3<f32>(0.0);
    }
    if kind == 9u { f0 = vec3<f32>(0.025); }
    if kind == 8u {
        // Powder-coated alloy retains a broad tinted return even outside direct sunlight.
        let pigment = sqrt(clamp(paint_linear(albedo), vec3<f32>(0.0), vec3<f32>(1.0)));
        f0 = mix(vec3<f32>(0.13), pigment, 0.32);
        body *= 0.83;
    }
    let highlight = visibility * rig.color[0].xyz * surface_brdf(n, v, sun, roughness, f0);
    if kind == 6u {
        // Existing tint/opacity controls absorption. Reflections grow towards grazing
        // angles, independently of tint, with no second clearcoat on the glass.
        let glass_f = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
        let pane_f = 0.04 + 0.96 * pow(1.0 - base_nv, 5.0);
        let alpha = clamp(opacity + (1.0 - opacity) * pane_f, 0.0, 1.0);
        // Bound the unresolved solar disc in the display-referred glass pass.
        let solar = highlight / (1.0 + max(highlight.r, max(highlight.g, highlight.b)));
        let reflected_rgb = paint_encoded((environment * glass_f * intensity + solar) * occlusion);
        let transmitted_rgb = paint_encoded(min(body, paint_linear(albedo) * 0.20) * (1.0 - pane_f));
        return vec4<f32>((transmitted_rgb * opacity + reflected_rgb) / max(alpha, 0.01), alpha);
    }
    let fresnel = layer_reflectance(f0, nv, roughness);
    let reflection = environment * fresnel * intensity;
    let dielectric_loss = 1.0 - max(fresnel.r, max(fresnel.g, fresnel.b));
    var grain = 1.0;
    if kind == 8u { grain = mix(flake_variation(local * 0.62), flake_variation(local * 1.30), 0.50); }
    var color = body * dielectric_loss + (reflection * mix(1.0, grain, 0.72) + highlight * grain) * occlusion;
    if kind == 3u || kind == 4u {
        let pigment = sqrt(clamp(paint_linear(albedo), vec3<f32>(0.0), vec3<f32>(1.0)));
        var flake_color = mix(vec3<f32>(0.48), pigment, 0.70);
        var flake_strength = 0.55;
        // Flakes displace part of the diffuse pigment response beneath the clearcoat.
        if kind == 3u {
            // Pigment filters the neutral flake return below the coat. Keep the strongest
            // channel and achromatic paints at their existing reflectance.
            let peak = max(max(pigment.r, pigment.g), pigment.b);
            let tint = max(pigment, vec3<f32>(0.025)) / max(peak, 0.025);
            // In shade the broader return comes primarily from the environment; retain the
            // pigment hue there while a directly lit flake still catches neutral sunlight.
            let direct_share = saturate(dot(n, sun)) * visibility;
            let silver = mix(vec3<f32>(0.48), 0.48 * tint, mix(0.64, 0.50, direct_share));
            flake_color = mix(silver, pigment, 0.70);
            if material.overlay.z > 0.5 {
                // Darker, saturated flanks with a broader near-facing pigment response.
                let face = smoothstep(0.08, 0.94, nv);
                let angle = mix(0.76, 1.08, face);
                let filtered = mix(tint, vec3<f32>(1.0), 0.10 + 0.17 * direct_share);
                flake_color = mix(0.48 * filtered, pigment, 0.66) * angle;
                flake_strength = 0.63;
                color *= mix(0.90, 1.02, face);
            }
            color -= body * dielectric_loss * flake_strength * flake_color;
        }
        if kind == 4u {
            // Retain the installed pearl facing-colour ramp; add a broad tinted lobe.
            flake_color = mix(vec3<f32>(0.08), pigment, 0.25);
            flake_strength = 0.35 + 0.25 * pow(1.0 - nv, 2.0);
        }
        let metallic_width = select(0.45, 0.39, material.overlay.z > 0.5);
        let flake_roughness = max(roughness, select(0.36, metallic_width, kind == 3u));
        let flake_env = layer_environment(reflected, flake_roughness, sharp);
        let flake_sun = visibility * rig.color[0].xyz * surface_brdf(n, v, sun, flake_roughness, flake_color);
        color += flake_strength * occlusion * (flake_env * layer_reflectance(flake_color, nv, flake_roughness)
            * intensity + flake_sun * variation);
    }
    if coat > 0.0 {
        let coat_roughness = select(coat_width, 0.18, kind == 7u || kind == 8u);
        let coat_f = layer_reflectance(vec3<f32>(0.04), nv, coat_roughness) * coat;
        let coat_env = layer_environment(coat_ray, coat_roughness, sharp);
        let coat_sun = visibility * rig.color[0].xyz * surface_brdf(n, v, sun, coat_roughness, vec3<f32>(0.04));
        color = color * (vec3<f32>(1.0) - coat_f) + occlusion
            * (coat_env * coat_f * intensity + coat_sun * coat);
    }
    return vec4<f32>(paint_encoded(color), opacity);
}
