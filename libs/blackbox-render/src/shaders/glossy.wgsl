// Glossy shading: three directional lights, a sun highlight and an environment reflection,
// every ramp driven by how much the surface faces the viewer. Written from
// docs/specs/car-assembly.md section 8. Output stays in the colour range of the target: no
// tone mapping here.

// Set only for planar-reflection captures: discard fragments behind `globals.clip_plane`. Left off elsewhere so
// the opaque draws of the main view keep early depth testing.
override CLIP_PLANE: bool = false;
struct Globals {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    light_dir: vec4<f32>,
    fog_color: vec4<f32>,
    // x = start, y = end
    fog_range: vec4<f32>,
    // Scattering fog (see the Rust `Globals`): Rayleigh xyz with w = on, Mie xyz with w = g, sun direction.
    scatter_rayleigh: vec4<f32>,
    scatter_mie: vec4<f32>,
    to_sun: vec4<f32>,
    surface_ambient: vec4<f32>,
    surface_diffuse: vec4<f32>,
    camera_right: vec4<f32>,
    clip_plane: vec4<f32>,
    water: vec4<f32>, air: vec4<f32>,
};

const PI_F: f32 = 3.14159265358979;

/// Atmospheric scattering: colour * E + in-scattered light.
/// E = exp(-(Br + Bm) * d); c is the angle cosine between view ray and sun.
fn scatter_fog(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera_pos.xyz;
    let far = length(offset); let fog = globals.scatter_rayleigh.w - 1.0;
    let d = mix(far, fog_path(world) * globals.to_sun.w, fog); let view = offset / max(far, 1e-4);
    let c = dot(view, globals.to_sun.xyz);
    let br = globals.scatter_rayleigh.xyz;
    let bm = globals.scatter_mie.xyz;
    let g = globals.scatter_mie.w;
    let sum = max(br + bm, vec3<f32>(1e-9));
    let e = exp(-(br + bm) * d);
    let hg = (1.0 - g) * (1.0 - g) / (4.0 * PI_F * pow(max(1.0 + g * g - 2.0 * g * c, 1e-6), 1.5));
    let rayleigh = 3.0 / (16.0 * PI_F) * (1.0 + c * c);
    let inscatter = (br * rayleigh + bm * hg) * (vec3<f32>(1.0) - e) / sum * mix(1.0, globals.surface_diffuse.w, fog) * mix(vec3(1.0), fog_glow(view), fog);
    return colour * e + inscatter * mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w);
}

// Three lights: direction towards the light (xyz), colour (xyz), then the ambient colour.
struct Rig {
    to_light: array<vec4<f32>, 3>, // light 0 w: custom sun angular slope variance
    color: array<vec4<f32>, 3>,
    ambient: vec4<f32>, // w = vertex-lit material specular scale
};

struct Material {
    diffuse_min: vec4<f32>,
    diffuse_range: vec4<f32>,
    specular_min: vec4<f32>, // w = arithmetic family: custom0 / vertex-lit1 / shadowed2
    specular_range: vec4<f32>, // w = clear cover over its own artwork (paint_layers.wgsl)
    // x = specular power, y = envmap min, z = envmap range, w = envmap power
    params: vec4<f32>,
    surface: vec4<f32>, // roughness, coat scale, reflection intensity, SurfaceKind
    // x = background actor; authored diffuse response, no local reflection correction
    // y = hemispheric ambient floor (converted mod cars), see `hemisphere_floor`
    lighting: vec4<f32>,
    overlay: vec4<f32>, // roughness, coat, directional flakes flag, surface kind
};

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var diffuse: texture_2d<f32>;
@group(1) @binding(1) var diffuse_sampler: sampler;
@group(2) @binding(0) var<uniform> rig: Rig;
@group(2) @binding(1) var env_map: texture_cube<f32>;
@group(2) @binding(2) var env_sampler: sampler;
@group(2) @binding(4) var env_faces: texture_2d_array<f32>;
struct Irradiance { coefficients: array<vec4<f32>, 18>, };
@group(2) @binding(3) var<uniform> irradiance: Irradiance;

fn environment_light(n: vec3<f32>) -> vec3<f32> {
    let basis = array<f32, 9>(0.282095, 0.488603 * n.y, 0.488603 * n.z, 0.488603 * n.x,
        1.092548 * n.x * n.y, 1.092548 * n.y * n.z, 0.315392 * (3.0 * n.z * n.z - 1.0),
        1.092548 * n.x * n.z, 0.546274 * (n.x * n.x - n.y * n.y));
    var light = vec3<f32>(0.0);
    for (var i = 0u; i < 9u; i++) {
        light += basis[i] * (irradiance.coefficients[i].xyz * shadow_data.environment.y
            + irradiance.coefficients[i + 9u].xyz * shadow_data.environment.z);
    }
    return max(light, vec3<f32>(0.0));
}
@group(3) @binding(0) var<uniform> material: Material;

// A floor for the indirect light of a surface that no light of the rig reaches: the rig's fill colours (the world's
// ambient light, or the viewer's cool fill) spread over the whole sphere, 40 percent weaker for a normal that faces
// down than for one that faces up (+z). Applied with `max`, so a panel the fills already light is not brightened and
// a black rig stays black.
// Share of its diffuse light a converted mod car keeps in the shadow of the original shadowed family.
const MOD_CAR_SHADOW_FLOOR: f32 = 0.55;

fn hemisphere_floor(n: vec3<f32>) -> vec3<f32> {
    let sky = n.z * 0.5 + 0.5;
    return material.lighting.y * (rig.color[1].xyz + rig.color[2].xyz + rig.ambient.xyz) * mix(0.6, 1.0, sky);
}

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color_bgra: vec4<f32>,
    @location(3) uv: vec2<f32>,
    // Per-instance model matrix, one column per attribute.
    @location(4) model_0: vec4<f32>,
    @location(5) model_1: vec4<f32>,
    @location(6) model_2: vec4<f32>,
    @location(7) model_3: vec4<f32>,
    @location(12) shadow_flags: vec4<f32>,
};

struct VsOut {
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) world: vec3<f32>,
    @location(4) original_diffuse: vec4<f32>,
    @location(5) original_specular: vec4<f32>,
    @location(6) original_reflection: vec3<f32>,
    @location(7) original_eye: vec3<f32>,
    @location(8) original_half: vec3<f32>,
    @location(9) original_normal: vec3<f32>,
    @location(10) original_light: vec3<f32>,
    @location(12) @interpolate(flat) environment_open: f32,
    // The pull on water in the model's frame, and whether the sun shadow falls on this instance.
    @location(14) @interpolate(flat) runoff: vec4<f32>,
    @location(13) local_position: vec3<f32>,
    // From the camera: world coordinates are too coarse for slopes a drop wide.
    @location(11) seen_from: vec3<f32>,
};

@vertex
fn vs_main(v: VsIn) -> VsOut {
    let model = mat4x4<f32>(v.model_0, v.model_1, v.model_2, v.model_3);
    let world = model * vec4<f32>(v.position, 1.0);
    var out: VsOut;
    out.environment_open = 1.0 - v.shadow_flags.z;
    out.clip = globals.view_proj * world;
    out.normal = (model * vec4<f32>(v.normal, 0.0)).xyz;
    out.color = v.color_bgra.zyxw;
    out.uv = v.uv;
    out.world = world.xyz;
    // In metres, so that drops keep their size on a model that is drawn larger or smaller.
    out.local_position = v.position * length(model[0].xyz);
    out.seen_from = world.xyz - globals.camera_pos.xyz;
    // The model's X axis points forward. Project world gravity into its local frame.
    out.runoff = vec4<f32>(-model[0].z - clamp(v.shadow_flags.w / 12.0, -3.0, 6.0), -model[1].z, -model[2].z,
        v.shadow_flags.x);
    original_vertex(&out, v, model);
    return out;
}

struct Shaded {
    rgb: vec3<f32>,
    // The texture's own alpha, for the alpha test.
    texture_alpha: f32,
    // Texture alpha times the material's diffuse alpha, for blending.
    alpha: f32,
};

fn shade(in: VsOut, receive_ao: bool) -> Shaded {
    if CLIP_PLANE && dot(globals.clip_plane, vec4<f32>(in.world, 1.0)) < 0.0 { discard; }
    var tex = textureSample(diffuse, diffuse_sampler, in.uv);
    var film = 0.0;
    if material.lighting.z > 0.5 { film = tex.a; tex.a = 1.0; }
    if material.specular_min.w > 0.5 { return original_pixel(in, tex); }
    let n = normalize(in.normal);
    let v = normalize(globals.camera_pos.xyz - in.world);

    // How much the surface faces the viewer.
    let f = max(dot(n, v), 0.01);
    // Baked occlusion: vertex colours of one half and above leave the surface unshadowed.
    let occlusion = saturate(2.0 * in.color.r);

    // A reduced view (the rear-view mirror) takes no sun shadow and no AO, as the scene pass does.
    let reduced = globals.fog_range.w > 0.5;
    let receiver = receiver_normal(in.world, n);
    // Screen masks and the main view's shadow/contact coverage do not describe captures.
    let main_view = globals.fog_range.w < 0.5;
    var visibility = 1.0;
    if main_view && in.runoff.w >= 1.0 {
        // The screen shadow mask belongs to the opaque seat, driver or street behind the pane.
        if !receive_ao && shadow_data.environment.w > 0.5 {
            shadow_footprint = shadow_receiver_footprint(in.world);
            visibility = sun_visibility(in.world, receiver);
        } else {
            visibility = direct_visibility(in.world, receiver, in.clip.xy);
        }
    }
    visibility *= cloud_visibility(in.world);
    var ao = 1.0;
    if receive_ao && main_view { ao = ambient_visibility(in.clip.xy); ao = take_bounce_light(in.clip.xy, ao); }
    else if main_view { bounced = rt_transparent_bounce(in.world, n); }
    var indirect = rig.ambient.xyz;
    for (var k = 1; k < 3; k++) {
        indirect += saturate(dot(n, rig.to_light[k].xyz) + 0.1) * rig.color[k].xyz;
    }
    if shadow_data.environment.x > 0.5 { indirect = rig.ambient.xyz + environment_light(n); }
    if material.lighting.y > 0.0 { indirect = max(indirect, hemisphere_floor(n)); }
    indirect *= in.environment_open*bounced;
    let direct = saturate(dot(n, rig.to_light[0].xyz) + 0.1) * rig.color[0].xyz * visibility;
    let light = direct + indirect * ao;

    let diff = covered_diffuse(material.diffuse_min + material.diffuse_range * f, film);
    let spec = material.specular_min.xyz + material.specular_range.xyz * pow(f, material.params.x);
    let panel = material.surface.w == 15.0;
    let surface = select(layered_surface(film), vec4<f32>(0.0), panel);
    let emissive = surface.w > 11.5;
    let finish_on = surface.w > 0.5 && shadow_data.environment.w > 0.5 && !emissive;
    let layered = finish_on && (surface.w > 1.5 || layered_paint_on());
    var diffuse_rgb = occlusion * light * diff.rgb * tex.rgb;
    if finish_on && material.lighting.x < 0.5 {
        diffuse_rgb = surface_diffuse(occlusion * direct * diff.rgb * tex.rgb,
            indirect * ao, diff.rgb * tex.rgb, occlusion);
    }
    var env_power = material.params.w;
    if surface.w > 0.5 && !finish_on { env_power *= surface.z; }
    let env_strength = material.params.y + material.params.z * pow(f, env_power);

    // Sun highlight: the sun mirrored about the normal, against the view direction. Only for
    // surfaces the sun reaches.
    let sun = rig.to_light[0].xyz;
    let n_sun = dot(n, sun);
    let mirrored = 2.0 * n_sun * n - sun;
    let glint = visibility * 2.0 * pow(saturate(dot(mirrored, v)), 16.0) * step(0.0, n_sun);

    let reflected = 2.0 * f * n - v; // The view vector mirrored about the normal.
    // Reproject sharp clearcoat against nearby geometry at the coat's width, independently
    // of how broadly the pigment below it scatters. Filter unresolved normal changes in motion.
    let painted = finish_on && material.lighting.w > 0.5;
    let water = select(0.0, globals.water.x * smoothstep(-0.55, 0.82, n.z), painted);
    let variance = min(0.05, 0.25 * (dot(dpdx(n), dpdx(n)) + dot(dpdy(n), dpdy(n))));
    let coat_width = coat_spread(surface, variance);
    let sharp_coat = painted && shadow_data.options.w > 0.5 && surface.y > 0.0 && layered;
    let probe_width = select(surface.x, coat_width, sharp_coat);
    var probe_ray = reflected;
    if finish_on && material.lighting.x < 0.5 { probe_ray = probe_direction(in.world, reflected, probe_width); }
    set_env_scale(surface.w, finish_on);
    let sharp_env = sharp_environment(in.world, n, reflected, textureSampleLevel(env_map, env_sampler, probe_ray, 0.0).rgb);
    var env = sharp_env;
    var sun_specular = glint * spec;
    var coat_scale = 1.0;
    var reflection_intensity = 1.0;
    var reflection_gain = env_strength * 0.5;
    if finish_on && !layered {
        let roughness = surface.x;
        env = surface_environment(probe_ray, roughness, sharp_env);
        // Unfiltered screen rays cannot describe a broad reflection lobe.
        if roughness < 0.5 {
            let screen_env = hybrid_environment(in.world, n, reflected, env);
            env = mix(env, screen_env, 1.0 - smoothstep(0.15, 0.5, roughness));
        }
        sun_specular = visibility * rig.color[0].xyz * surface_highlight(n, v, sun, roughness, spec);
        coat_scale = surface.y;
        reflection_intensity = surface.z;
        // Rough dielectric paint still reflects light when the old authored ramp is zero.
        let grazing = max(1.0 - roughness, 0.04);
        // Rough finishes spread the grazing sheen farther around curved panels.
        let exponent = mix(5.0, 3.0, smoothstep(0.35, 0.52, roughness));
        let dielectric = 0.04 + (grazing - 0.04) * pow(1.0 - saturate(dot(n, v)), exponent);
        reflection_gain = max(reflection_gain, dielectric);
    }
    if !finish_on { env = hybrid_environment(in.world, n, reflected, env); }
    // Environment reflections fade where AO is dark; sun highlights keep their direct visibility.
    // Car paint keeps its full reflection: screen-space AO reads a car's own curves as occluders.
    let specular_ao = in.environment_open;
    reflection_intensity *= in.environment_open;

    var out: Shaded;
    out.rgb = diffuse_rgb
        + sun_specular * diff.a * occlusion
        + env * (occlusion * reflection_gain * diff.a * reflection_intensity);
    let rough_paint = finish_on && !layered && surface.x >= 0.45;
    var surface_alpha = diff.a;
    var drops = CarWater(n, 0.0, 0.0, 0.0);
    if layered {
        let layer_albedo = select(diff.rgb * tex.rgb, tex.rgb, surface.w > 10.5);
        var layer_normal = n;
        var layer_ray = probe_ray;
        var layer_sharp = sharp_env;
        if u32(surface.w + 0.1) == 6u && globals.water.x > 0.001 {
            drops = car_water(n, in.seen_from, in.local_position, globals.water.x, in.runoff.xyz, true);
            if drops.cover > 0.0 {
                layer_normal = drops.normal;
                layer_ray = probe_direction(in.world, reflect(-v, layer_normal), surface.x);
                // Thin water keeps the pane's own (traced) reflection; only a drop shows the stored one.
                let through = env_scale * textureSampleLevel(env_map, env_sampler, layer_ray, 0.0).rgb;
                layer_sharp = mix(sharp_env, through, smoothstep(0.03, 0.3, drops.cover));
            }
        }
        let color = car_layers(layer_normal, saturate(dot(n,v)), v, sun, diffuse_rgb, layer_albedo, diff.a,
            visibility, occlusion, specular_ao, in.local_position, layer_sharp, in.world, layer_ray, coat_width, surface);
        let pane = drops_on_glass(color, drops, n, v);
        out.rgb = pane.rgb;
        surface_alpha = pane.a;
    }
    if rough_paint {
        let matte_env = layer_environment(probe_ray, surface.x, sharp_env);
        out.rgb = rough_paint_color(diffuse_rgb, matte_env, sun_specular,
            reflection_gain, reflection_intensity, occlusion, diff.a);
        if shadow_data.options.w > 0.5 && coat_scale > 0.0 {
            // The film retains its printed colour and gets a tighter dielectric reflection.
            coat_scale = mix(coat_scale, 0.82, film);
            let coat_roughness = mix(max(surface.x * 0.85, 0.35), 0.23, film);
            let coat_env = layer_environment(probe_ray, coat_roughness, sharp_env);
            let fresnel = 0.04 + (1.0 - coat_roughness - 0.04) * pow(1.0 - f, 5.0);
            let coat_sun = visibility * rig.color[0].xyz * surface_highlight(n, v, sun, coat_roughness, vec3<f32>(0.0));
            let underlying = paint_linear(out.rgb) * (1.0 - fresnel * coat_scale);
            out.rgb = paint_encoded(underlying + coat_scale * occlusion * diff.a
                * (coat_env * fresnel * reflection_intensity + coat_sun));
        }
    }
    if !layered && !rough_paint && shadow_data.options.w > 0.5 && coat_scale > 0.0
        && (material.lighting.x < 0.5 || finish_on) {
        let fresnel = 0.04 + 0.96 * pow(1.0 - saturate(dot(n, v)), 5.0);
        let h = normalize(v + rig.to_light[0].xyz);
        let ndh = saturate(dot(n, h));
        let a2 = 0.0144;
        let d = a2 / (3.14159265 * pow(ndh * ndh * (a2 - 1.0) + 1.0, 2.0));
        let coat = min(d * 0.04 * saturate(n_sun) * 0.25, 2.0) * visibility;
        let coat_env = select(env, sharp_env, finish_on);
        out.rgb = out.rgb * (1.0 - fresnel * 0.4 * coat_scale)
            + coat_env * fresnel * 0.4 * coat_scale * reflection_intensity + rig.color[0].xyz * coat * coat_scale;
    }
    if water > 0.001 {
        drops = car_water(n, in.seen_from, in.local_position, globals.water.x, in.runoff.xyz, false);
        let satin = select(0.0, 1.0 - film, rough_paint || (layered && surface.w == 1.0 && surface.x >= 0.45));
        out.rgb = drops_on_paint(out.rgb, drops, n, v, in.world, sun, visibility, occlusion, reflection_intensity,
            smoothstep(0.0, 0.25, water), satin * (1.0 - drops.cover));
    }
    if emissive {
        let source = paint_linear(tex.rgb);
        let strength = smoothstep(0.22, 0.7, max(source.r, max(source.g, source.b)));
        var base = paint_linear(out.rgb);
        // Daylight keeps the original 0.6 lamp gain; only the night factor raises it to 1.25.
        var emission = source * strength * mix(0.6, 1.25, saturate(shadow_data.local_options.w));
        if material.surface.w > 12.5 {
            let red_mask = lens_weight(tex.rgb, source.r, strength, saturate(shadow_data.local_options.w));
            let red_base = vec3<f32>(base.r, min(base.g, base.r * 0.12), min(base.b, base.r * 0.04));
            base = mix(base, red_base, red_mask * 0.65);
            let level = select(0.94, 0.42, surface.w == 14.0);
            emission = vec3<f32>(1.0, 0.015, 0.005) * source.r * red_mask * mix(0.4, level, saturate(shadow_data.local_options.w));
        }
        out.rgb = paint_encoded(base + emission);
    }
    out.texture_alpha = tex.a;
    out.alpha = tex.a * surface_alpha;

    if main_view && shadow_data.debug.x > 0.5 {
        out.rgb = lighting_debug_colour(in.world, receiver, in.clip.xy);
        return out;
    }

    let night = mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w);
    if !emissive {
        // Night dims the paint's own colour fully, but what it reflects only by half (in log terms), as on the wet
        // road: otherwise a glossy coat loses its reflections and reads matte in the dark.
        let reflected = max(out.rgb - diffuse_rgb, vec3(0.0));
        out.rgb = min(out.rgb, diffuse_rgb)*paint_night_tint(night,painted,n.z) + reflected*sqrt(night);
    }
    if globals.fog_range.w < 0.5 {
        // Glossy finishes also mirror the lamps themselves, near sharply on a clear coat, each lamp at its own size.
        let roughness = select(0.3, surface.x, finish_on);
        let gloss = 1.0 - smoothstep(0.15, 0.55, roughness);
        let lobe = select(mix(48.0, 384.0, gloss), 1.0/(1.0/mix(48.0, 1600.0, gloss*gloss) + variance), finish_on);
        let lamp = lamp_response(clamp(spec, vec3(0.0), vec3(1.0)), diff.rgb * tex.rgb, surface.w);
        let local = surface_lights(in.world,n,globals.camera_pos.xyz-in.world,lamp.w,lamp_normal(n, drops),
            select(0.0, drop_lobe(lobe, drops), gloss > 0.0 && !emissive),0.0,select(0.0, shadow_data.car_night.w, finish_on),vec2(0.0),true);
        let coat_fresnel = 0.04 + 0.96 * pow(1.0 - saturate(dot(n, v)), 5.0);
        out.rgb += local.returned*mix(0.5,1.0,occlusion) + tex.rgb*diff.rgb*local.diffuse + lamp.rgb*diff.a*occlusion*local.specular
            + local.glint*lamp_share(lobe, drops)*gloss*mix(0.5, 1.0, coat_fresnel)*diff.a*occlusion*select(1.0, mix(1.0, shadow_data.car_night.y, saturate(shadow_data.local_options.w)), finish_on);
    }
    if panel { out.rgb = max(out.rgb, panel_light(tex.rgb, in.uv, shadow_data.local_options.w)); }
    let distance = length(in.world - globals.camera_pos.xyz);
    let fog = clamp((distance - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001), 0.0, 1.0);
    if globals.scatter_rayleigh.w > 0.5 {
        out.rgb = scatter_fog(out.rgb, in.world);
        return out;
    }
    out.rgb = mix(out.rgb, globals.fog_color.rgb * mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w), fog);
    return out;
}

@fragment
fn fs_opaque(in: VsOut) -> @location(0) vec4<f32> {
    let c = shade(in, true);
    return vec4<f32>(c.rgb, select(1.0, c.alpha, material.specular_min.w > 0.5 && globals.fog_range.w < 3.5));
}

@fragment
fn fs_alpha_test(in: VsOut) -> @location(0) vec4<f32> {
    let c = shade(in, true);
    let alpha = select(c.texture_alpha, c.alpha, material.specular_min.w > 0.5);
    if alpha < 0.5 {
        discard;
    }
    return vec4<f32>(c.rgb, select(1.0, c.alpha, material.specular_min.w > 0.5 && globals.fog_range.w < 3.5));
}

@fragment
fn fs_blend(in: VsOut) -> @location(0) vec4<f32> {
    let c = shade(in, false);
    return vec4<f32>(c.rgb, c.alpha);
}

// Source behavior is specified before implementation in car-material-shading.md.
fn safe_unit(v: vec3<f32>) -> vec3<f32> { return v / max(length(v), 1e-9); }
fn original_vertex(out: ptr<function, VsOut>, v: VsIn, model: mat4x4<f32>) {
    if material.specular_min.w < 0.5 { return; }
    let local_from_world = transpose(mat3x3(model[0].xyz, model[1].xyz, model[2].xyz));
    let n = v.normal;
    let eye_position = local_from_world * (globals.camera_pos.xyz - model[3].xyz);
    let eye = safe_unit(eye_position - v.position);
    let first_light = local_from_world * rig.to_light[0].xyz;
    let facing = max(dot(n, eye), 0.01);
    let occlusion = clamp(2.0 * (*out).color.r, 0.0, 1.0);
    var light = vec3<f32>(0.0);
    for (var k = 0; k < 3; k++) {
        light += clamp(dot(n, local_from_world * rig.to_light[k].xyz) + 0.1, 0.0, 1.0) * rig.color[k].xyz;
    }
    // Only converted mod cars set the floor; the stock cars keep the original arithmetic.
    if material.lighting.y > 0.0 { light = max(light, hemisphere_floor(safe_unit((*out).normal))); }
    let diff = material.diffuse_min + material.diffuse_range * facing;
    let spec_power = clamp(material.params.x, -128.0, 128.0);
    let env_power = clamp(material.params.w, -128.0, 128.0);
    let spec = (material.specular_min.xyz + material.specular_range.xyz * pow(facing, spec_power)) * rig.ambient.w;
    let env = material.params.y + material.params.z * pow(facing, env_power);
    (*out).original_diffuse = clamp(vec4(occlusion * light * diff.rgb, diff.a), vec4(0.0), vec4(1.0));
    (*out).original_specular = clamp(vec4(occlusion * spec, occlusion * env), vec4(0.0), vec4(1.0));
    (*out).original_reflection = (model * vec4(2.0 * facing * n - eye, 0.0)).xyz;
    (*out).original_eye = eye;
    (*out).original_half = safe_unit(eye + first_light);
    (*out).original_normal = n;
    (*out).original_light = first_light;
}
// D3D9 cube filtering clamps within one face; hardware cube filtering is seamless.
fn original_environment(direction: vec3<f32>) -> vec3<f32> {
    let a = abs(direction);
    var face = 0;
    var coordinate = vec2<f32>(-direction.z, -direction.y);
    var major = a.x;
    // Exact major-axis ties choose Z, then Y, then X.
    if a.z >= a.x && a.z >= a.y {
        major = a.z;
        face = select(5, 4, direction.z >= 0.0);
        coordinate = vec2(select(-direction.x, direction.x, direction.z >= 0.0), -direction.y);
    } else if a.y >= a.x {
        major = a.y;
        face = select(3, 2, direction.y >= 0.0);
        coordinate = vec2(direction.x, select(-direction.z, direction.z, direction.y >= 0.0));
    } else {
        face = select(1, 0, direction.x >= 0.0);
        coordinate = vec2(select(direction.z, -direction.z, direction.x >= 0.0), -direction.y);
    }
    let uv = coordinate / max(major, 1e-9) * 0.5 + vec2(0.5);
    return textureSampleLevel(env_faces, env_sampler, uv, face, 0.0).rgb;
}
fn original_pixel(in: VsOut, tex: vec4<f32>) -> Shaded {
    let n = safe_unit(in.normal);
    let direction = reflect(safe_unit(in.world - globals.camera_pos.xyz), n);
    let env = hybrid_environment(in.world, n, direction, original_environment(in.original_reflection));
    let diff = in.original_diffuse;
    let spec = in.original_specular;
    var highlight = 2.0 * pow(clamp(dot(in.original_normal, in.original_half), 0.0, 1.0), 8.0);
    var environment_gain = 1.0;
    var visibility = 1.0;
    if material.specular_min.w > 1.5 && globals.fog_range.w < 1.5 {
        let light = in.original_light;
        let reflection = 2.0 * dot(in.original_normal, light) * in.original_normal - light;
        highlight = 2.0 * pow(clamp(dot(reflection, in.original_eye), 0.0, 1.0), 16.0);
        environment_gain = 0.5;
        if in.runoff.w >= 1.0 {
            visibility = car_direct_visibility(in.world, receiver_normal(in.world, in.normal), in.clip.xy);
        }
    }
    visibility *= mix(1.0, cloud_visibility(in.world), 0.35);
    var out: Shaded;
    // The shadowed family gates the whole diffuse light by the shadow, so the side of a bike the sun does not reach is
    // black; a converted mod car (ambient floor set) keeps at least MOD_CAR_SHADOW_FLOOR of its diffuse in shadow.
    var diffuse_gate = visibility;
    if material.lighting.y > 0.0 { diffuse_gate = max(visibility, MOD_CAR_SHADOW_FLOOR); }
    var raw = diff.rgb * tex.rgb * diffuse_gate + highlight * diff.a * spec.rgb * visibility * visibility
        + env * spec.a * diff.a * environment_gain;
    if material.surface.w<=11.5 { raw *= mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w); }
    if globals.fog_range.w < 0.5 {
        let local = surface_lights(in.world,n,globals.camera_pos.xyz-in.world,32.0,n,0.0,0.0,0.0,vec2(0.0),true);
        raw += local.returned + tex.rgb*clamp(material.diffuse_min.rgb+material.diffuse_range.rgb*0.5,vec3(0.05),vec3(1.0))*local.diffuse + spec.rgb*local.specular;
    }
    out.rgb = clamp(raw,vec3(0.0),vec3(1.0));
    if globals.camera_pos.w>1.5 { out.rgb=max(raw,vec3(0.0)); }
    out.texture_alpha = tex.a;
    out.alpha = clamp(tex.a * diff.a, 0.0, 1.0);
    return out;
}
