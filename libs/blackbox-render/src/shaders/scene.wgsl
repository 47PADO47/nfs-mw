// Placeholder shading: diffuse texture x vertex colour, one directional light
// plus ambient, linear distance fog. The games' own effects are D3D9 fx_2_0
// programs embedded in their executables (see docs/formats/shaders.md).

// Set per pipeline: pre-lit world geometry (vertex colour x 2, no sun) vs lit models.
override PRELIT: bool = false;
// Texture alpha is an emission mask for this opaque material.
override MASKED_EMISSIVE: bool = false;
// Added light that shows only as far as its instance emits: the flares and lit windows of a city whose lamps are off by day.
override GLOW_CARD: bool = false;
// Skinned characters: the caller lit the vertices, so the vertex colour is the whole light (character_pixel).
override CHARACTER: bool = false;
// Off for the sky, which sits beyond the fog.
override FOG: bool = true;
override WORLD_KIND: u32 = 0u;
// A camera marker uses just the original ambient, sun and atmospheric terms.
override WORLD_MARKER: bool = false;
// The surface stands for a cluster of leaves (trees, hedges); the enhanced skylight lights it as one.
override LEAVES: bool = false;
override DISTANT_SCENERY: bool = false;
// Blended artwork can be emissive; only opaque unlit surfaces receive night lighting.
override NIGHT_OPAQUE: bool = false;
// 0 for draws that add or subtract light: fog fades them, the grey is already in what they are drawn on.
override FOG_SHARE: f32 = 1.0;
// Set only for planar-reflection captures: discard fragments behind `globals.clip_plane`. Left off elsewhere so
// the opaque draws of the main view keep early depth testing.
override CLIP_PLANE: bool = false;

struct Globals {
    view_proj: mat4x4<f32>,
    camera_pos: vec4<f32>,
    light_dir: vec4<f32>,
    fog_color: vec4<f32>,
    // x = start, y = end, z = texture LOD bias
    fog_range: vec4<f32>,
    // Scattering fog (see the Rust `Globals`): Rayleigh xyz with w = on, Mie xyz with w = g, sun direction.
    scatter_rayleigh: vec4<f32>,
    scatter_mie: vec4<f32>,
    to_sun: vec4<f32>,
    // Lighting colours of the world surfaces: ambient xyz with w = 1 when on, diffuse xyz.
    surface_ambient: vec4<f32>,
    surface_diffuse: vec4<f32>,
    camera_right: vec4<f32>,
    clip_plane: vec4<f32>,
    water: vec4<f32>,
    // Ground fog (`weather_fog.wgsl`).
    air: vec4<f32>,
};

const PI_F: f32 = 3.14159265358979;

/// The atmospheric scattering fog (`docs/specs/time-of-day.md`): `colour·E + in-scattered`, with
/// `E = exp(−(Br + Bm)·d)` and the in-scattered light for the angle `c` between the view ray and the sun.
fn scatter_fog(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    let offset = world - globals.camera_pos.xyz;
    let far = length(offset);
    let fog = globals.scatter_rayleigh.w - 1.0;
    let d = mix(far, fog_path(world) * globals.to_sun.w, fog);
    let view = offset / max(far, 1e-4);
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

@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var diffuse: texture_2d<f32>;
@group(1) @binding(1) var diffuse_sampler: sampler;
struct PlanarReceiver { projection: mat4x4<f32>, options: vec4<f32> };
@group(1) @binding(2) var planar_image: texture_2d<f32>;
@group(1) @binding(3) var planar_sampler: sampler;
@group(1) @binding(4) var<uniform> planar: PlanarReceiver;
@group(1) @binding(5) var<uniform> texture_scroll: vec4<f32>;

struct VsIn {
    @location(0) position: vec3<f32>,
    @location(1) normal: vec3<f32>,
    @location(2) color_bgra: vec4<f32>,
    @location(3) uv: vec2<f32>,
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
fn instance_emission(i: InstanceIn) -> f32 { return i.shadow_flags.y; }
// instance input: end

struct VsOut {
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) normal: vec3<f32>,
    @location(1) color: vec4<f32>,
    @location(2) uv: vec2<f32>,
    @location(3) world: vec3<f32>,
    @location(4) world_ambient: vec3<f32>,
    @location(5) world_diffuse: vec3<f32>,
    @location(6) world_scatter: vec3<f32>,
    @location(7) @interpolate(flat) receives_shadow: u32,
    @location(8) @interpolate(flat) emission: f32,
};

@vertex
fn vs_main(v: VsIn, placed: InstanceIn) -> VsOut {
    let model = instance_model(placed);
    let world = model * vec4<f32>(v.position, 1.0);
    var out: VsOut;
    out.receives_shadow = instance_receives_shadow(placed);
    out.emission = instance_emission(placed);
    out.clip = globals.view_proj * world;
    out.normal = (model * vec4<f32>(v.normal, 0.0)).xyz;
    if WORLD_MARKER {
        // For a uniformly scaled rotation this is equivalent to normalizing the sun in model space.
        // Preserve the authored normal length, but remove the animated marker scale.
        out.normal /= max(length(model[0].xyz), 1e-6);
    }
    out.color = v.color_bgra.zyxw;
    out.uv = v.uv;
    out.world = world.xyz;
    let terms = world_vertex(world.xyz, out.normal, out.color.rgb);
    out.world_ambient = terms.ambient;
    out.world_diffuse = terms.diffuse;
    out.world_scatter = terms.scatter;
    return out;
}

fn material_emission(shaded: vec4<f32>, source: vec4<f32>, in: VsOut) -> vec4<f32> {
    if texture_scroll.w > 0.5 && globals.fog_range.w < 0.5 {
        // The bright optical insert returns headlights to the driver. Its dark bezel and housing stay diffuse.
        let lens = smoothstep(0.25, 0.60, max(max(source.r, source.g), source.b));
        if lens > 0.0 {
            let view = globals.camera_pos.xyz - in.world;
            let incident = retro_incident(in.world, in.normal, view, 0.032, RETRO_STUD);
            let gain = 24.0 * incident;
            return extended_output(vec4(shaded.rgb + source.rgb * lens * gain / (1.0 + gain * 0.35), shaded.a));
        }
    }
    var rgb = shaded.rgb;
    if globals.fog_range.w < 0.5 {
        rgb += sheet_return(texture_scroll.w, in.world, in.normal, globals.camera_pos.xyz-in.world, source.rgb, rgb);
    }
    if !MASKED_EMISSIVE { return vec4(rgb, shaded.a); }
    let distance = length(in.world - globals.camera_pos.xyz);
    let fog = clamp((distance - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001), 0.0, 1.0);
    return extended_output(vec4<f32>(rgb + source.rgb * source.a * in.emission * (1.0 - fog), shaded.a));
}

// The painted light alone. The strongest lit sign has an emission of about 0.6, at which a card shows in full.
fn glow_card(source: vec4<f32>, in: VsOut) -> vec4<f32> {
    let distance = length(in.world - globals.camera_pos.xyz);
    let fog = clamp((distance - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001), 0.0, 1.0);
    let power = clamp(in.emission * 1.6, 0.0, 1.0) * (1.0 - fog);
    return extended_output(vec4<f32>(min(source.rgb * in.color.rgb * 2.0, vec3<f32>(1.0)), source.a * in.color.a * power));
}

// A tiled texture the game flagged (`texture_scroll.z`) varies so its repeats do not show (`texture_variation.wgsl`). The
// reads use the pixel's own (biased) gradients, so they match the single read in mip level. Off, or unflagged: the one
// authored read.
fn sample_diffuse(uv: vec2<f32>, world: vec3<f32>) -> vec4<f32> {
    let layers = min(texture_scroll.w, 0.0);
    if layer_varies(texture_scroll.z, layers) || (takes_decals(layers) && globals.fog_range.w < 0.5) {
        return layered_diffuse(diffuse, diffuse_sampler, uv, world, globals.camera_pos.xyz, globals.fog_range.z, texture_scroll.z, layers);
    }
    let bias = exp2(globals.fog_range.z);
    let gx = dpdx(uv) * bias;
    let gy = dpdy(uv) * bias;
    let footprint = max(length(dpdx(world)), length(dpdy(world)));
    let code = texture_scroll.z;
    if !tile_varies(code) { return textureSampleBias(diffuse, diffuse_sampler, uv, globals.fog_range.z); }
    let tone = tile_tone(world, footprint, code);
    if !tile_shifts(code) {
        let one = textureSampleBias(diffuse, diffuse_sampler, uv, globals.fog_range.z);
        if !tile_stains(code) { return vec4(one.rgb * tone, one.a); }
        return vec4(one.rgb * tone * tile_stain(diffuse, diffuse_sampler, uv, gx, gy, world, code), one.a);
    }
    let shift = tile_shift(uv, vec2<f32>(textureDimensions(diffuse)), world, code);
    let a = textureSampleGrad(diffuse, diffuse_sampler, uv + shift.a, gx, gy);
    let b = textureSampleGrad(diffuse, diffuse_sampler, uv + shift.b, gx, gy);
    let mixed = mix(a, b, tile_blend(shift, a.rgb, b.rgb));
    return vec4(mixed.rgb * tone, mixed.a);
}

fn shade(in: VsOut, receive_ao: bool) -> vec4<f32> {
    if CLIP_PLANE && dot(globals.clip_plane, vec4<f32>(in.world, 1.0)) < 0.0 { discard; }
    let source = sample_diffuse(in.uv + texture_scroll.xy, in.world);
    if GLOW_CARD { return glow_card(source, in); }
    let texel = vec4<f32>(source.rgb, select(source.a, 1.0, MASKED_EMISSIVE));
    if WORLD_MARKER {
        let rgb = 2.0 * texel.rgb * (in.world_ambient + in.world_diffuse) + in.world_scatter;
        return extended_output(vec4(rgb, texel.a * in.color.a));
    }
    if WORLD_KIND > 0u && globals.light_dir.w > 0.5 {
        return material_emission(world_pixel(in, texel, receive_ao), source, in);
    }
    let base = texel * in.color;
    if CHARACTER { return character_pixel(in, base); }
    let receiver = receiver_normal(in.world, in.normal);
    if FOG && globals.fog_range.w < 0.5 && shadow_data.debug.x > 0.5 {
        return vec4<f32>(lighting_debug_colour(in.world, receiver, in.clip.xy), base.a);
    }
    var lit: vec3<f32>;
    var ao = 1.0;
    if receive_ao && FOG && globals.fog_range.w < 0.5 { ao = ambient_visibility(in.clip.xy); ao = take_bounce_light(in.clip.xy, ao); }
    if PRELIT {
        lit = min(base.rgb * 2.0, vec3<f32>(1.0));
        if FOG { lit *= prelit_illumination(in.color.rgb, world_ambient_normal(receiver,in.clip.xy,ao), ao, scene_visibility(in.world, receiver, in.clip.xy, in.receives_shadow) * cloud_visibility(in.world)); }
    } else {
        let n = normalize(in.normal);
        let diffuse_light = max(dot(n, -globals.light_dir.xyz), 0.0);
        // Thin parts are often seen from behind: give back faces a little light.
        let back_light = max(dot(-n, -globals.light_dir.xyz), 0.0) * 0.25;
        // The game's ambient and diffuse colours when the lighting is on; the fixed 0.35 and 0.65 otherwise.
        let on = globals.surface_ambient.w > 0.5;
        let ambient = select(vec3<f32>(0.35), globals.surface_ambient.xyz, on);
        let diffuse = select(vec3<f32>(0.65), globals.surface_diffuse.xyz, on);
        lit = base.rgb * (ambient * world_environment(world_ambient_normal(n,in.clip.xy,ao)) * ao + diffuse * diffuse_light * scene_visibility(in.world, receiver, in.clip.xy, in.receives_shadow) * cloud_visibility(in.world) + back_light * ao);
    }
    lit *= mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w);
    if globals.fog_range.w < 0.5 { lit += texel.rgb*local_lighting(in.world,receiver); }
    let distance = length(in.world - globals.camera_pos.xyz);
    var fog = clamp((distance - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001), 0.0, 1.0);
    if !FOG {
        fog = 0.0;
    }
    if FOG && globals.scatter_rayleigh.w > 0.5 {
        return material_emission(vec4<f32>(distant_night(scatter_fog(lit, in.world), in.world), base.a), source, in);
    }
    return material_emission(vec4<f32>(distant_night(mix(lit, globals.fog_color.rgb * mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w), fog), in.world), base.a), source, in);
}

// A skinned character (docs/specs/nis-player-2.md section 9.6): texture times the light its vertices carry, with no
// sun, ambient, shadow or night response, and the alpha doubled as the original's character pixel stage does. Fogged
// like the other models.
fn character_pixel(in: VsOut, base: vec4<f32>) -> vec4<f32> {
    let alpha = min(base.a * 2.0, 1.0);
    if globals.scatter_rayleigh.w > 0.5 { return vec4<f32>(scatter_fog(base.rgb, in.world), alpha); }
    let distance = length(in.world - globals.camera_pos.xyz);
    let fog = clamp((distance - globals.fog_range.x) / max(globals.fog_range.y - globals.fog_range.x, 0.001), 0.0, 1.0);
    let fog_colour = globals.fog_color.rgb * mix(vec3(1.0), vec3(0.30, 0.35, 0.45), shadow_data.local_options.w);
    return vec4<f32>(mix(base.rgb, fog_colour, fog), alpha);
}

fn distant_night(colour: vec3<f32>, world: vec3<f32>) -> vec3<f32> {
    if DISTANT_SCENERY {
        let distant = smoothstep(60.0, 180.0, distance(world, globals.camera_pos.xyz));
        return colour * mix(1.0, 0.40, shadow_data.local_options.w * distant * clear_air());
    }
    return colour;
}

// Baked vertex illumination already contains shade. Reserve more of dark authored art for
// ambient light instead of applying a second full-strength sun shadow over it. No albedo unbaking.
fn prelit_illumination(authored: vec3<f32>, normal: vec3<f32>, ao: f32, visibility: f32) -> vec3<f32> {
    if shadow_data.world.x < 0.5 {
        return pow(0.35 * ao * world_environment(normal) + vec3(0.65 * visibility), vec3(1.0 / 2.2));
    }
    let baked_luma = dot(max(authored * 2.0, vec3<f32>(0.0)), vec3<f32>(0.2126, 0.7152, 0.0722));
    let baked_shade = 1.0 - smoothstep(0.2, 0.9, baked_luma);
    let ambient_share = mix(shadow_data.world.y, 0.9, baked_shade);
    var illumination = ambient_share * ao * world_environment(normal) + vec3((1.0 - ambient_share) * visibility);
    if globals.surface_ambient.w > 0.5 {
        let ambient = max(globals.surface_ambient.xyz, vec3<f32>(0.0));
        let luma = dot(ambient, vec3<f32>(0.2126, 0.7152, 0.0722));
        let tint = mix(vec3<f32>(1.0), clamp(ambient / max(luma, 0.001), vec3<f32>(0.65), vec3<f32>(1.35)), smoothstep(0.001, 0.01, luma));
        let sky_facing = 0.5 + 0.5 * clamp(normal.z, -1.0, 1.0);
        let weight = (1.0 - visibility) * shadow_data.world.z * sky_facing;
        illumination += ambient_share * ao * (tint - vec3<f32>(1.0)) * weight;
    }
    return pow(clamp(illumination, vec3<f32>(0.0), vec3<f32>(1.0)), vec3<f32>(1.0 / 2.2));
}

@fragment
fn fs_opaque(in: VsOut) -> @location(0) vec4<f32> {
    return vec4<f32>(shade(in, true).rgb, 1.0);
}

@fragment
fn fs_alpha_test(in: VsOut) -> @location(0) vec4<f32> {
    // Match each surface family's alpha before the lighting and shadow work.
    let texture_alpha = textureSampleBias(diffuse, diffuse_sampler, in.uv, globals.fog_range.z).a;
    var alpha = texture_alpha * in.color.a;
    if WORLD_KIND > 0u && globals.light_dir.w > 0.5 {
        alpha = select(alpha, texture_alpha, WORLD_KIND == 2u) * select(1.0, 2.0, WORLD_KIND == 3u);
    }
    if CHARACTER { alpha *= 2.0; }
    // World-family coverage also includes authored half-alpha walls. Keep genuine texture holes.
    // Independent behavior reference: docs/specs/world-material-routing.md.
    let cutoff = select(0.5, 0.375, WORLD_KIND == 1u || WORLD_KIND == 3u || WORLD_KIND == 4u);
    if select(alpha < cutoff, alpha <= cutoff, WORLD_KIND == 1u || WORLD_KIND == 3u || WORLD_KIND == 4u) {
        discard;
    }
    let c = shade(in, true);
    return vec4<f32>(c.rgb, 1.0);
}

@fragment
fn fs_blend(in: VsOut) -> @location(0) vec4<f32> {
    let floor = shade(in, false);
    if planar.options.x < 0.5 || globals.fog_range.w > 0.5 { return floor; }
    let projected = planar.projection * vec4<f32>(in.world, 1.0);
    if projected.w <= 0.0 { return floor; }
    let uv = vec2<f32>(projected.x, -projected.y) / projected.w * 0.5 + vec2<f32>(0.5);
    if any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)) { return floor; }
    let car = textureSampleLevel(planar_image, planar_sampler, uv, 0.0);
    let alpha = floor.a + car.a * (1.0 - floor.a);
    return vec4<f32>((floor.rgb * floor.a + car.rgb * (1.0 - floor.a)) / max(alpha, 1e-6), alpha);
}

fn scene_visibility(world: vec3<f32>, n: vec3<f32>, pixel: vec2<f32>, receives_shadow: u32) -> f32 {
    if receives_shadow == 0u { return 1.0; }
    if globals.fog_range.w > 2.5 { return capture_sun_visibility(world, n); }
    if globals.fog_range.w > 0.5 { return 1.0; }
    return direct_visibility(world, n, pixel);
}
