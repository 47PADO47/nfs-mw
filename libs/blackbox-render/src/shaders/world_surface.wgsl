// Authored surface families; contract: docs/specs/world-material-routing.md.
// Light/scattering are evaluated at vertices, with D3D9 COLOR saturation before interpolation.
struct WorldTerms { ambient: vec3<f32>, diffuse: vec3<f32>, scatter: vec3<f32>, };
fn world_vertex(world: vec3<f32>, normal: vec3<f32>, color: vec3<f32>) -> WorldTerms {
    var out: WorldTerms;
    out.ambient = color;
    out.diffuse = vec3<f32>(0.0);
    out.scatter = vec3<f32>(0.0);
    if WORLD_KIND == 0u || WORLD_KIND >= 3u || (!WORLD_MARKER && globals.light_dir.w < 0.5) { return out; }
    let n = normal;
    let lambert = clamp(dot(n, -globals.light_dir.xyz), 0.0, 1.0);
    var ambient = color * 0.35;
    var direct = vec3<f32>(0.65 * lambert);
    if globals.surface_ambient.w > 0.5 {
        ambient = globals.surface_ambient.xyz * globals.fog_color.w * color;
        direct = globals.surface_diffuse.xyz * lambert;
    }
    var extinction = vec3<f32>(1.0);
    if globals.scatter_rayleigh.w > 0.5 {
        let delta = globals.camera_pos.xyz - world;
        let distance = length(delta);
        let d = clamp(distance * globals.to_sun.w, 0.0, 2500.0);
        let c = dot(delta / max(distance, 1e-6), globals.to_sun.xyz);
        let br = globals.scatter_rayleigh.xyz;
        let bm = globals.scatter_mie.xyz;
        let g = globals.scatter_mie.w;
        let sum = br + bm;
        extinction = min(exp(-sum * d), vec3<f32>(1.0));
        let phase_r = 3.0 / (16.0 * PI_F) * (1.0 + c * c);
        let phase_m = (1.0 - g) * (1.0 - g) / (4.0 * PI_F * pow(max(1.0 + g*g - 2.0*g*c, 1e-6), 1.5));
        let s = (br * phase_r + bm * phase_m) * (vec3<f32>(1.0) - extinction) / max(sum, vec3<f32>(1e-9));
        out.scatter = clamp(s * globals.surface_diffuse.w, vec3<f32>(0.0), vec3<f32>(1.0));
    }
    extinction = mix(vec3(1.0), extinction, clear_air());
    if WORLD_KIND == 1u { ambient *= extinction; }
    if WORLD_KIND == 2u { direct *= extinction; }
    out.ambient = clamp(ambient, vec3<f32>(0.0), vec3<f32>(1.0));
    out.diffuse = clamp(direct, vec3<f32>(0.0), vec3<f32>(1.0));
    return out;
}
// The sunlight on the far side of a crown, as a share of that on its sunlit side.
const LEAF_SPREAD = 0.8;
// The share of that light that still arrives through the leaves of the same plant.
const LEAF_THROUGH = 0.6;
// The sunlight that a leaf passes on, given how much of the sun reaches it directly. The cards of a crown stand for loose
// leaves but shadow each other like boards. So look again from beyond the plant: only other things block the light there.
fn leaf_sunlight(world: vec3<f32>, visibility: f32) -> f32 {
    if visibility > 0.99 || globals.fog_range.w > 0.5 { return visibility; }
    let depth = select(4.0, 15.0, WORLD_KIND == 2u);
    let sun = shadow_data.sun.xyz;
    return max(visibility, LEAF_THROUGH * capture_sun_visibility(world + sun * depth, sun));
}
fn world_pixel(in: VsOut, dry: vec4<f32>, receive_ao: bool) -> vec4<f32> {
    var texel = dry;
    if WORLD_KIND >= 3u {
        let alpha = texel.a * in.color.a * select(1.0, 2.0, WORLD_KIND == 3u);
        var rgb = 2.0 * texel.rgb * in.color.rgb;
        if NIGHT_OPAQUE && shadow_data.local_options.w > 0.0 {
            rgb *= mix(vec3(1.0), vec3(0.30, 0.35, 0.45), shadow_data.local_options.w);
            if globals.fog_range.w < 0.5 { rgb += shadow_data.local_options.w * 2.0 * texel.rgb * local_lighting(in.world, receiver_normal(in.world, in.normal)); }
        }
        return extended_output(vec4<f32>(weather_fogged(rgb, in.world, FOG_SHARE, shadow_data.local_options.w), alpha));
    }
    let receiver = receiver_normal(in.world, in.normal);
    if globals.fog_range.w < 0.5 && shadow_data.debug.x > 0.5 {
        return vec4<f32>(lighting_debug_colour(in.world, receiver, in.clip.xy), 1.0);
    }
    // Rain lies on opaque and cutout scenery; blended draws are shadows, decals and wire over ground that is wet itself.
    var film = NO_FILM;
    if receive_ao && !MASKED_EMISSIVE && rain_falls(globals.fog_range.w) {
        if LEAVES {
            // The cards of a crown stand for loose leaves, which reflect nothing in common: they only darken. Crowns
            // overlap over much of the screen, so they take no other test.
            film.kind = RAIN_PLANT;
            film.wet = shadow_data.wet.x;
            texel = vec4(rain_albedo(texel.rgb, film), texel.a);
        } else {
            film = rain_film(in.world, receiver, in.normal, rain_kind(texture_scroll.w));
            texel = vec4(rain_albedo(texel.rgb, film), texel.a);
        }
    }
    var ao = 1.0;
    if receive_ao && globals.fog_range.w < 0.5 { ao = ambient_visibility(in.clip.xy); ao = take_bounce_light(in.clip.xy, ao); }
    var visibility = 1.0;
    if WORLD_KIND != 2u || shadow_data.projected.x < 0.5 {
        visibility = scene_visibility(in.world, receiver, in.clip.xy, in.receives_shadow);
    }
    var ambient = in.world_ambient;
    var direct = in.world_diffuse * visibility;
    if LEAVES && shadow_data.world.w > 0.0 && globals.surface_ambient.w > 0.5 {
        // A leaf card represents a cluster of leaves. Its authored normal can
        // face away from both the camera and sun. Retain the painted variation
        // while allowing skylight through gaps in that cluster.
        // The extra skylight and transmission fall away at dusk. Local
        // lamps below still illuminate leaves with their full intensity.
        // Under an overcast they fall away as well, or trees glow above ground that has lost the sun.
        let amount = saturate(shadow_data.world.w)*mix(1.0,0.25,shadow_data.local_options.w)*(1.0-shadow_data.cloud.z);
        let sky = globals.surface_ambient.xyz * globals.fog_color.w;
        let fill = max(0.78*sky-ambient,vec3(0.0));
        ambient += amount*(0.62*fill+0.18*ambient);
        ao = mix(ao,1.0,0.55*amount);
        // The authored normals point away from the middle of the crown, so its far half would get no sun and a tree would
        // go dark as the camera passes it. Real leaves face every way and pass sunlight on. That light still respects
        // cloud cover and geometry shadows.
        let facing = clamp(dot(in.normal,-globals.light_dir.xyz),0.0,1.0);
        direct += globals.surface_diffuse.xyz*(amount*LEAF_SPREAD*(1.0-facing)*leaf_sunlight(in.world,visibility));
    }
    let clouds = cloud_visibility(in.world);
    var light = ambient * world_environment(world_ambient_normal(in.normal,in.clip.xy,ao)) * ao + direct * clouds;
    light *= mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w);
    let alpha = select(texel.a * in.color.a, texel.a, WORLD_KIND == 2u);
    var local = vec3(0.0);
    var lamps = vec3(0.0);
    let eye = globals.camera_pos.xyz - in.world;
    if globals.fog_range.w < 0.5 {
        // The plain highlight, not the glint: this shader covers most of the screen, and carrying the code for streaks and
        // mirrored lamps slows it even in dry weather.
        let reached = local_lights(in.world, receiver, eye, film.power, receiver, 0.0, 0.0, 0.0, vec2(0.0));
        local = reached.diffuse + 0.7*reached.pool;
        lamps = reached.specular;
    }
    // Daytime in-scattering can otherwise light far scenery as if the sun were still up.
    var rgb = 2.0 * texel.rgb * (light + local);
    if LEAVES && film.wet > 0.0 {
        // Wet leaves catch the light where one looks along the crown.
        let rim = 1.0 - abs(dot(in.normal, eye)) / max(length(eye), 1e-4);
        rgb += light * (0.9 * film.wet * rim * rim * dot(texel.rgb, texel.rgb));
    }
    if !LEAVES && film.gloss > 0.0 {
        let sun = select(vec3(0.65), globals.surface_diffuse.rgb, globals.surface_ambient.w > 0.5);
        let sunlit = visibility * clouds;
        rgb = rain_shine(rgb, film, in.normal, eye, RainLight(-globals.light_dir.xyz, sun, globals.fog_color.rgb, lamps, sunlit, ao));
    }
    rgb += in.world_scatter * clear_air() * mix(1.0,0.035,shadow_data.local_options.w);
    if globals.scatter_rayleigh.w < 0.5 {
        let d = length(in.world - globals.camera_pos.xyz);
        let fog = clamp((d - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001), 0.0, 1.0);
        rgb = mix(rgb, globals.fog_color.rgb * mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w), fog);
    }
    return extended_output(vec4<f32>(weather_fogged(distant_night(rgb, in.world), in.world, FOG_SHARE, shadow_data.local_options.w), alpha));
}

// What stays of the authored scattering.
fn clear_air() -> f32 { return clamp(2.0 - globals.scatter_rayleigh.w, 0.0, 1.0); }

// HDR-only extension of final RGB; intermediate authored arithmetic remains intact.
fn extended_output(c:vec4<f32>)->vec4<f32> {
    if globals.camera_pos.w>1.5 { return vec4(max(c.rgb,vec3(0.0)),clamp(c.a,0.0,1.0)); }
    return clamp(c,vec4(0.0),vec4(1.0));
}
