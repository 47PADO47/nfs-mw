// Tangent-space scenery; docs/specs/world-normal-materials.md.
// Set only for planar-reflection captures: discard fragments behind `globals.clip_plane`. Left off elsewhere so
// the opaque draws of the main view keep early depth testing.
override CLIP_PLANE: bool = false;
struct Globals {
    view_proj: mat4x4<f32>, camera_pos: vec4<f32>, light_dir: vec4<f32>,
    fog_color: vec4<f32>, fog_range: vec4<f32>, scatter_rayleigh: vec4<f32>,
    scatter_mie: vec4<f32>, to_sun: vec4<f32>, surface_ambient: vec4<f32>, surface_diffuse: vec4<f32>,
    camera_right: vec4<f32>, clip_plane: vec4<f32>, water: vec4<f32>, air: vec4<f32>,
};
struct Offset { value: vec4<f32>, material: vec4<f32>, road: vec4<f32> };
// parallax: depth in metres (0 off), most samples, fade distance. road: detail strength (0 off), repeats per metre, fade
// distance, on. paint: on, retroreflection, markers, RT film sky. variation: strength (0 off), 1 / scale, flags, on
// (`road_surface.wgsl`).
struct Light { specular: vec4<f32>, reflection: vec4<f32>, water: vec4<f32>, wet_tuning: vec4<f32>, parallax: vec4<f32>, controls: vec4<f32>, road: vec4<f32>, paint: vec4<f32>, variation: vec4<f32>, looks: array<vec4<f32>, 16>, shelter: vec4<f32>, roofed: array<vec4<f32>, 96> };
@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var diffuse_texture: texture_2d<f32>;
@group(1) @binding(1) var normal_texture: texture_2d<f32>;
@group(1) @binding(2) var specular_texture: texture_2d<f32>;
@group(1) @binding(3) var material_sampler: sampler;
@group(1) @binding(4) var<uniform> uv_offset: Offset;
@group(1) @binding(5) var<uniform> light: Light;
@group(1) @binding(6) var reflection_texture: texture_2d<f32>;
struct Input {
    @location(0) position: vec3<f32>, @location(1) normal: vec3<f32>,
    @location(2) color_bgra: vec4<f32>, @location(3) uv: vec2<f32>,
    @location(8) tangent: vec4<f32>,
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
    @invariant @builtin(position) clip: vec4<f32>,
    @location(0) uv: vec2<f32>, @location(1) ambient: vec4<f32>,
    @location(2) light: vec3<f32>, @location(3) eye: vec3<f32>,
    @location(4) extinction: vec3<f32>, @location(5) scatter: vec3<f32>,
    @location(6) world: vec3<f32>,
    @location(7) projected_reflection: vec4<f32>,
    @location(8) normal: vec3<f32>,
    @location(9) tangent: vec3<f32>, @location(10) binormal: vec3<f32>,
    @location(11) @interpolate(flat) receives_shadow: u32,
};
fn unit(v: vec3<f32>) -> vec3<f32> { return v / max(length(v), 1e-9); }
@vertex
fn vs_main(v: Input, placed: InstanceIn) -> Output {
    let model = instance_model(placed);
    let world = model * vec4(v.position, 1.0);
    // Collapsed UVs can leave NaNs in the authored basis. The PC shaders lose
    // direct light and highlights here, but retain ambient, fog and reflection.
    let exponent = vec4<u32>(0x7f800000u);
    let finite = all((bitcast<vec4<u32>>(v.tangent) & exponent) != exponent);
    let basis = select(vec4(0.0), v.tangent, finite);
    let tangent = (model * vec4(basis.xyz, 0.0)).xyz;
    let normal = (model * vec4(v.normal, 0.0)).xyz;
    let binormal = (model * vec4(cross(v.normal, basis.xyz)*basis.w, 0.0)).xyz;
    let eye = unit(globals.camera_pos.xyz-world.xyz);
    let to_light = -globals.light_dir.xyz;
    var out: Output;
    out.receives_shadow = instance_receives_shadow(placed);
    out.clip = globals.view_proj*world;
    out.projected_reflection = vec4(0.5*(out.clip.x+out.clip.w),0.5*(-out.clip.y+out.clip.w),out.clip.z,out.clip.w);
    out.world = world.xyz;
    out.normal = normal;
    out.tangent = tangent; out.binormal = binormal;
    out.uv = v.uv+uv_offset.value.xy;
    let projected_normal = select(vec3(0.0), normal, finite);
    out.light = unit(vec3(dot(tangent,to_light),dot(binormal,to_light),dot(projected_normal,to_light)));
    out.eye = vec3(dot(tangent,eye),dot(binormal,eye),dot(projected_normal,eye));
    let ambient = select(vec3(0.35), globals.surface_ambient.rgb*globals.fog_color.w, globals.surface_ambient.w>0.5);
    out.ambient = clamp(vec4(ambient*v.color_bgra.zyx,v.color_bgra.a),vec4(0.0),vec4(1.0));
    out.extinction = vec3(1.0);
    out.scatter = vec3(0.0);
    if globals.scatter_rayleigh.w>0.5 {
        let delta = globals.camera_pos.xyz-world.xyz;
        let distance = length(delta);
        let d = clamp(distance*globals.to_sun.w,0.0,2500.0);
        let c = dot(unit(delta),globals.to_sun.xyz);
        let br = globals.scatter_rayleigh.rgb;
        let bm = globals.scatter_mie.rgb;
        let g = globals.scatter_mie.w;
        let sum = br+bm;
        let e = min(exp(-sum*d),vec3(1.0));
        let phase_r = 3.0/(16.0*3.14159265358979)*(1.0+c*c);
        let phase_m = (1.0-g)*(1.0-g)/(4.0*3.14159265358979*pow(max(1.0+g*g-2.0*g*c,1e-6),1.5));
        out.extinction = e;
        out.scatter = clamp((br*phase_r+bm*phase_m)*(vec3(1.0)-e)/max(sum,vec3(1e-9))*globals.surface_diffuse.w,vec3(0.0),vec3(1.0));
    }
    return out;
}
// Parallax occlusion mapping from the normal map's alpha (1 = top of the relief). A texture mod stores a height there;
// stock normal maps are DXT1 (alpha 1 everywhere) and come out flat. The view ray marches down through the height in
// layers, then the crossing between the last two is interpolated (relief mapping's secant step). The UV shift per metre
// of depth comes from the screen-space Jacobian of the surface, so it holds whatever the UV scale. Derivatives are taken
// before any pixel-dependent return. `world` is the shift in world metres, for lookups that are not in the texture's UV.
struct Parallax { uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, world: vec3<f32> };
// The offset at which texture variation mostly reads the material at this pixel: the relief is marched there.
var<private> relief_shift: vec2<f32>;
fn relief_depth(uv: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> f32 {
    return 1.0 - textureSampleGrad(normal_texture, material_sampler, uv + relief_shift, gx, gy).a;
}
fn parallax_uv(in: Output) -> Parallax {
    let ux = dpdx(in.uv);
    let uy = dpdy(in.uv);
    let px = dpdx(in.world);
    let py = dpdy(in.world);
    let bias = exp2(globals.fog_range.z);
    var out = Parallax(in.uv, ux * bias, uy * bias, vec3(0.0));
    let depth = light.parallax.x;
    if depth <= 0.0 || globals.fog_range.w > 0.5 { return out; }
    let distance = length(in.world - globals.camera_pos.xyz);
    let fade = 1.0 - smoothstep(0.6 * light.parallax.z, light.parallax.z, distance);
    let v = unit(in.eye);
    if fade <= 0.0 || v.z <= 0.02 { return out; }
    let det = ux.x * uy.y - ux.y * uy.x;
    if abs(det) < 1e-14 { return out; }
    // Metres per UV unit along u (the tangent) and v (the binormal).
    let scale = vec2(length((px * uy.y - py * ux.y) / det), length((py * ux.x - px * uy.x) / det));
    if min(scale.x, scale.y) < 1e-6 { return out; }
    // Going a depth d into the surface moves the ray -v.xy / v.z * d along it; grazing views are clamped.
    let shift = v.xy / max(v.z, 0.2) * depth * fade / scale;
    var sampled = relief_depth(in.uv, out.gx, out.gy);
    if sampled <= 0.0 { return out; }
    let budget = mix(light.parallax.y, max(4.0, light.parallax.y * 0.25), v.z);
    // At grazing angles a long ray on the road can span less than one pixel.
    // Project the whole UV offset back through the texture gradients and keep
    // four samples per pixel or source texel, up to the configured budget.
    let pixels = vec2(shift.x*uy.y-shift.y*uy.x,shift.y*ux.x-shift.x*ux.y)/det;
    let texels = shift*vec2<f32>(textureDimensions(normal_texture));
    let needed = ceil(4.0*min(length(pixels),length(texels)));
    let steps = max(i32(min(budget,max(6.0,needed))),1);
    let step = 1.0 / f32(steps);
    var layer = 0.0;
    var uv = in.uv;
    var last_layer = 0.0;
    var last_sampled = sampled;
    var last_uv = uv;
    for (var i = 0; i < steps && layer < sampled; i++) {
        last_layer = layer;
        last_sampled = sampled;
        last_uv = uv;
        layer += step;
        uv = in.uv - shift * layer;
        sampled = relief_depth(uv, out.gx, out.gy);
    }
    let before = last_sampled - last_layer;
    let after = sampled - layer;
    out.uv = mix(last_uv, uv, clamp(before / max(before - after, 1e-5), 0.0, 1.0));
    let moved = out.uv - in.uv;
    out.world = ((px * uy.y - py * ux.y) * moved.x + (py * ux.x - px * uy.x) * moved.y) / det;
    return out;
}
fn shade(in: Output, receive_ao: bool) -> vec4<f32> {
    if CLIP_PLANE && dot(globals.clip_plane, vec4<f32>(in.world, 1.0)) < 0.0 { discard; }
    place_material(in.uv, in.world);
    let relief = parallax_uv(in);
    let maps = read_material(in.uv, in.world, relief);
    var tex = maps.colour;
    let normal_tex = maps.normal;
    var spec_tex = maps.specular;
    var n = unit(2.0*normal_tex.rgb-vec3(1.0));
    // A contract texture's alpha is its paint mask (docs/specs/road-surface-detail.md, "Paint mask channel"): keep it, and
    // put the stand-in reflection mask where the shading reads one. Stock materials never take this branch.
    road_oil = 0.0;
    if uv_offset.material.y > 2.5 { road_alpha_mask = tex.a; tex.a = mix(0.25, 0.45, tex.a); }
    // Road surface detail, paint and variation (F8, `road_surface.wgsl`): nothing of it runs while all are off.
    road_paint = 0.0;
    rain_reach = rain_exposure(in.world);
    var road = RoadShading(0.0, 0.0);
    let road_on = road_surface_on();
    if road_on { road = road_surface(in, relief, &tex, &spec_tex, &n); }
    tex = vec4(material_decals(in.world, tex.rgb, in.tangent, in.binormal, &n, &spec_tex),tex.a);
    let film = scenery_film(in,n,receive_ao);
    if film.wet > 0.0 { tex = vec4(rain_albedo(tex.rgb,film),tex.a); }
    let l = unit(in.light);
    let v = unit(in.eye);
    let d = dot(n,l);
    let reflection = 2.0*d*n-l;
    var highlight = pow(clamp(dot(reflection,v),0.0,1.0),light.specular.w);
    let shading_normal = unit(in.tangent*n.x+in.binormal*n.y+in.normal*n.z);
    var alpha2 = 0.0;
    if light.controls.x > 0.5 {
        var roughness = uv_offset.material.x;
        if road_on { roughness = clamp(roughness+road.roughness,0.3,1.0); }
        alpha2 = roughness*roughness*roughness*roughness;
        if light.controls.y > 0.5 {
            let dx = dpdx(shading_normal);
            let dy = dpdy(shading_normal);
            alpha2 = min(1.0, alpha2+min(0.25*(dot(dx,dx)+dot(dy,dy)),0.16));
        }
        if road_on { alpha2 = min(1.0, alpha2+road.variance); }
        highlight = world_highlight(n,v,l,alpha2);
    }
    let diffuse_light = select(vec3(0.65),globals.surface_diffuse.rgb,globals.surface_ambient.w>0.5);
    var specular = highlight*light.specular.rgb*spec_tex.rgb;
    var reflected = vec3(0.0);
    if uv_offset.value.z>0.5 {
        specular *= 2.0*light.reflection.y;
        let reflection_uv = in.projected_reflection.xy/in.projected_reflection.w;
        // Enhanced environment shading replaces the legacy sample completely.
        if !(light.reflection.z>0.5 && uv_offset.value.w>0.5 && light.water.x>0.0) {
            let sample = textureSampleBias(reflection_texture,material_sampler,reflection_uv,globals.fog_range.z);
            reflected = sample.rgb*(2.0*spec_tex.r)*tex.a*in.ambient.a*light.reflection.x;
        }
    }
    let plane = receiver_normal(in.world,in.normal);
    if globals.fog_range.w<0.5 && shadow_data.debug.x>0.5 {
        return vec4<f32>(lighting_debug_colour(in.world,plane,in.clip.xy),1.0);
    }
    var q = 1.0;
    if globals.fog_range.w<0.5 && in.receives_shadow != 0u { q = direct_visibility(in.world,plane,in.clip.xy); }
    if globals.fog_range.w>2.5 && in.receives_shadow != 0u { q = capture_sun_visibility(in.world,plane); }
    var ao = 1.0;
    q *= cloud_visibility(in.world);
    if receive_ao && globals.fog_range.w<0.5 { ao = ambient_visibility(in.clip.xy); ao = take_bounce_light(in.clip.xy, ao); }
    let ambient = in.ambient.rgb*world_environment(world_ambient_normal(shading_normal,in.clip.xy,ao));
    // The legacy capture is a dry road's broad reflection: the rough end of the wet road's range (0.32).
    reflected *= specular_occlusion(ao,dot(n,v),0.32);
    var surface = 2.0*(tex.rgb*ambient*ao+(tex.rgb*diffuse_light*clamp(d,0.0,1.0)+specular)*q+reflected);
    // A wet receiver walks its local lights once, for the dry terms below and its own glint.
    var local = LocalLights();
    var local_done = false;
    // A wet receiver applies the night tint itself, to its own lighting only (`wet_surface`).
    if uv_offset.value.z>0.5 && light.wet_tuning.x>0.5 && light.water.x>0.0 {
        surface = wet_surface(in, tex, spec_tex, n, l, v, diffuse_light, q, ao, surface, alpha2, &local, &local_done, receive_ao);
    } else {
        surface *= mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w);
    }
    if globals.fog_range.w < 0.5 {
        if !local_done { local = local_lights(in.world,shading_normal,globals.camera_pos.xyz-in.world,32.0,shading_normal,film.power,alpha2,0.0,vec2(film.streak,0.0)); }
        surface += 2.0*(tex.rgb*local.diffuse+pool_albedo(tex.rgb)*local.pool) + spec_tex.rgb*local.specular;
        if film.wet > 0.0 {
            surface = rain_shine(surface,film,film_normal(in,shading_normal),globals.camera_pos.xyz-in.world,
                RainLight(-globals.light_dir.xyz,diffuse_light,globals.fog_color.rgb,local.glint,q,ao));
        }
        if road_paint > 0.0 { surface += road_retroreflection(in.world,shading_normal,globals.camera_pos.xyz-in.world,tex.rgb); }
        surface += sheet_return(uv_offset.material.w, in.world, in.normal, globals.camera_pos.xyz-in.world, tex.rgb, surface);
    }
    let clear = clamp(2.0-globals.scatter_rayleigh.w,0.0,1.0);
    var rgb = surface*mix(vec3(1.0),in.extinction,clear)+in.scatter*clear*mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w);
    rgb = weather_fogged(rgb,in.world,1.0,shadow_data.local_options.w);
    if globals.scatter_rayleigh.w<0.5 {
        let distance = length(in.world-globals.camera_pos.xyz);
        let fog = clamp((distance-globals.fog_range.x)/max(globals.fog_range.y-globals.fog_range.x,0.001),0.0,1.0);
        rgb = mix(rgb,globals.fog_color.rgb*mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w),fog);
    }
    if uv_offset.value.z>0.5 { return extended_output(vec4(rgb,1.0)); }
    return extended_output(vec4(rgb,tex.a*in.ambient.a));
}
@fragment fn fs_opaque(in: Output) -> @location(0) vec4<f32> { return vec4(shade(in,true).rgb,1.0); }
@fragment fn fs_alpha_test(in: Output) -> @location(0) vec4<f32> {
    let color = shade(in,true);
    if color.a<0.5 { discard; }
    return vec4(color.rgb,1.0);
}
@fragment fn fs_blend(in: Output) -> @location(0) vec4<f32> { return shade(in,false); }

// HDR-only extension of final RGB; intermediate authored arithmetic remains intact.
fn extended_output(c:vec4<f32>)->vec4<f32> {
    if globals.camera_pos.w>1.5 { return vec4(max(c.rgb,vec3(0.0)),clamp(c.a,0.0,1.0)); }
    return clamp(c,vec4(0.0),vec4(1.0));
}

// Independent enhanced response. Existing authored masks remain reflection eligibility, not water depth.
fn puddle_relief(in:Output)->f32 {
    if light.reflection.w < 0.5 { return 0.0; }
    // Recover divergence of the horizontal geometric normal in world metres.
    // A concave cross-section has converging normals; a crown has diverging normals.
    let dx = dpdx(in.world.xy);
    let dy = dpdy(in.world.xy);
    let nx = dpdx(unit(in.normal).xy);
    let ny = dpdy(unit(in.normal).xy);
    let det = dx.x*dy.y-dy.x*dx.y;
    let curvature = (nx.x*dy.y-ny.x*dx.y+ny.y*dx.x-nx.y*dy.x)*sign(det)/max(abs(det),1e-10);
    return clamp(-curvature*1.5,-0.14,0.14);
}
fn road_rain()->f32 { return max(light.water.w,0.0); }
fn road_drying()->f32 { return max(-light.water.w,0.0); }
// Thin haze that the sun draws from a wet road, as far up as a knee: how much of the road it hides. One looks through more
// of it the flatter one looks, so it is only there in the distance. `lit` is the sun's light on this spot.
fn road_haze(p:vec2<f32>,rise:f32,lit:f32)->f32 {
    let amount = road_drying()*lit*(1.0-shadow_data.local_options.w);
    // Close by there is next to nothing of it.
    let far = 1.0-smoothstep(0.18,0.30,rise);
    if amount*far <= 0.0 { return 0.0; }
    let banks = 0.35+0.6*wet_noise(p*0.06+light.water.z*vec2(0.018,0.011));
    return amount*far*0.22*(1.0-exp(-0.055*banks/max(rise,0.02)));
}
fn pooled_coverage(in:Output, relief:f32, colour:vec3<f32>, footprint:f32)->f32 {
    let world = in.world.xy;
    if on_paving() { return paving_pool(world,footprint,relief,colour); }
    if light.wet_tuning.y<0.0 { return 0.0; }
    let p = world/max(light.wet_tuning.z,0.25);
    let field = 0.7*wet_noise(p)+0.3*wet_noise(p*3.7+vec2(19.0));
    let threshold = light.wet_tuning.y-relief;
    if light.wet_tuning.x>1.5 && uv_offset.material.y>0.5 {
        return drainage_pool(in,field,threshold);
    }
    // Widen edges when patches fall below a pixel; no screen-anchored dither or temporal history.
    let width = max(0.025+0.06*road_drying(),fwidth(field));
    return smoothstep(threshold-width,threshold+width,field)*light.water.y;
}
fn wet_linear(c:vec3<f32>)->vec3<f32> { return pow(max(c,vec3(0.0)),vec3(2.2)); }
fn wet_encoded(c:vec3<f32>)->vec3<f32> { return pow(max(c,vec3(0.0)),vec3(1.0/2.2)); }
fn wet_capture(uv:vec2<f32>,pixel:vec2<f32>)->vec3<f32> {
    return textureSampleLevel(reflection_texture,material_sampler,clamp(uv,pixel*0.5,vec2(1.0)-pixel*0.5),0.0).rgb;
}
fn wet_surface(in:Output,tex:vec4<f32>,spec_tex:vec4<f32>,n:vec3<f32>,l:vec3<f32>,
    v:vec3<f32>,diffuse_light:vec3<f32>,q:f32,ao:f32,dry:vec3<f32>,alpha2:f32,
    local:ptr<function,LocalLights>,local_done:ptr<function,bool>,opaque:bool)->vec3<f32> {
    // Only upward authored reflective receivers. Vertical walls never acquire procedural pools.
    let slope = smoothstep(0.90,0.995,unit(in.normal).z);
    var damp = light.water.x*slope*rain_reach;
    let ray_footprint = max(length(dpdx(in.world)),length(dpdy(in.world)));
    let pool = pooled_coverage(in,puddle_relief(in)-0.35*(1.0-rain_reach),tex.rgb,ray_footprint)*slope*min(4.0*rain_reach,1.0);
    let paving = on_paving();
    let drainage = light.wet_tuning.x>1.5;
    if paving { damp *= mix(1.0,0.10+0.90*paving_film,road_drying()); }
    if drainage { damp = max(damp,pool); }
    let p = in.world.xy;
    let footprint = max(length(dpdx(p)),length(dpdy(p)));
    // Normal-map variance within the pixel: a glint narrower than it would sparkle, so it widens instead (Toksvig).
    let normal_variance = dot(dpdx(n),dpdx(n))+dot(dpdy(n),dpdy(n));
    // The RT redraw adds sharp hits only in pools when contours are on, unless Ray Reconstruction can resolve the
    // scattered rays of the film. Elsewhere keep the film and any light lenses already drawn. Finish all derivatives
    // first.
    if RT_ROAD_REDRAW && light.reflection.w > 0.5 && pool <= 0.0 && !road_film_traced() { discard; }
    // Finish derivatives before a pixel-dependent return. Vertical receivers are dry.
    // Night dims what the surface itself is lit by, in the encoded space the dry road uses (`shade`); light the
    // water carries from elsewhere (reflections, lamp glints) keeps its own brightness, as wet asphalt at night does.
    let night = mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w);
    if damp <= 0.0 { return dry*night; }
    let ripple_fade = 1.0-smoothstep(0.12,0.8,footprint);
    let phase = light.water.z*0.785398163;
    let ripples = vec2(sin(dot(p,vec2(7.3,4.1))+phase),cos(dot(p,vec2(-3.7,8.9))-phase*2.0));
    var ripple = ripples*(0.012*light.wet_tuning.w*road_rain()*pool*ripple_fade);
    if light.reflection.w > 0.5 {
        ripple = vec2(0.0);
        let strength = pool*road_rain()*light.wet_tuning.w*(1.0-smoothstep(0.015,0.08,footprint));
        if strength > 0.0 {
            let wave = drop_wave(p*1.8,light.water.z)+drop_wave(p*2.2+vec2(0.37),light.water.z*1.25);
            let tilt = vec3(wave,0.0);
            ripple = vec2(dot(tilt,unit(in.tangent)),dot(tilt,unit(in.binormal)))*strength*0.8;
        }
    }
    // Sheen (F8): a continuous film between the pools fills part of the micro-relief and polishes the surface. `film`
    // is the gloss of the whole receiver: the sheen's share of a mirror pool, or the pool itself.
    var sheen = light.controls.z;
    // Paint is not porous: water lies on it as a continuous, glossier film (`road_surface.wgsl`).
    if road_paint > 0.0 { sheen = mix(sheen,1.0,0.7*road_paint); }
    // Saturation fills pores well before water pools. Worn parts polish first.
    // The existing specular map follows the road UVs, including its filtered
    // detail in the distance. Keep zero sheen and the deep pool response intact.
    let saturation = smoothstep(0.10,0.90,damp);
    if drainage {
        let polish = select(smoothstep(0.08,0.62,spec_tex.r),paving_film,paving);
        let finish = mix(0.63*sheen,sheen+sheen*(1.0-sheen)*(0.36+0.54*polish),saturation);
        sheen = mix(finish,sheen,pool);
        if paving { sheen *= mix(paving_film,1.0,pool); }
    }
    let film = max(pool,0.45*sheen);
    // Water smooths the road micro-normal, but keeps its geometric slope.
    let water_n = unit(mix(n,vec3(ripple,1.0),max(pool*0.94,0.55*sheen)));
    let nv = clamp(dot(water_n,v),0.0,1.0);
    let film_cover = select(0.0,saturation*sheen*(1.0-pool),drainage);
    // Blend in the broader road slope at grazing angles. The ripple normal
    // still drives mirror reflections and the asphalt grain still breaks up sun.
    let film_nv = mix(nv,clamp(v.z,0.0,1.0),0.50*film_cover);
    let fresnel = 0.02+0.98*pow(1.0-film_nv,5.0);
    let mask = clamp(2.0*spec_tex.r*tex.a*in.ambient.a,0.0,1.0);
    // The legacy mask already attenuates the old nonphysical reflection. Keep its zero regions,
    // but let a continuous water layer approach dielectric reflectance within eligible regions.
    var water_mask = mix(mask,smoothstep(0.0,0.08,mask),pool+0.46*film_cover);
    // The authored mask of paving is made for a faint dry gloss; its water is as clear as the road's.
    if paving { water_mask = max(water_mask,max(pool,saturation*0.9*paving_film)); }
    var reflectance = fresnel*(mix(mix(0.3,0.75,sheen),1.0,pool)+0.16*film_cover)*water_mask;
    // Slabs stay rough under their film: along the ground they pale a little, and never turn into a sheet of sky.
    if paving { reflectance = min(reflectance,mix(0.16*paving_film,0.55,pool)); }
    // Receiver pixel size for the road march's origin bias. Derivatives must stay in uniform control flow.
    let world_footprint = ray_footprint;
    var filtered = vec3(0.0);
    let road_environment_path = light.reflection.z > 0.5 && uv_offset.value.w>0.5;
    // Same roughness as the road environment lookup: a damp film (0.32) to a near-mirror pool (0.07).
    let occlusion = specular_occlusion(ao,nv,mix(0.32,0.07,film));
    // The capture taps only serve the paths that do not trace the road environment.
    if !road_environment_path && reflectance > 0.0 {
        let uv = in.projected_reflection.xy/in.projected_reflection.w;
        let pixel = vec2(1.0)/vec2<f32>(textureDimensions(reflection_texture));
        let radius = mix(3.5,0.35,film);
        let center = wet_capture(uv,pixel);
        // Spatially filtered film; pooled water retains the capture's detail. No fabricated parallax offsets.
        filtered = (wet_capture(uv+pixel*vec2(radius,0.0),pixel)
            +wet_capture(uv-pixel*vec2(radius,0.0),pixel)
            +wet_capture(uv+pixel*vec2(0.0,radius),pixel)
            +wet_capture(uv-pixel*vec2(0.0,radius),pixel)+center*4.0)/8.0;
    }
    let shading_normal = unit(in.tangent*water_n.x+in.binormal*water_n.y+in.normal*water_n.z);
    let base = 2.0*tex.rgb*(in.ambient.rgb*world_environment(world_ambient_normal(shading_normal,in.clip.xy,ao))*ao+diffuse_light*max(dot(water_n,l),0.0)*q);
    // Keep glints narrow across the lane, with the vertical stretch of a wet road.
    let night_film = select(0.0,shadow_data.local_options.w,drainage);
    let smooth_power = mix(mix(24.0,96.0,sheen),mix(192.0,328.0,night_film),pool);
    // Water hides the micro-normal it covers, in proportion to how flat it made the receiver.
    let covered = max(pool*0.94,0.55*sheen);
    // A lamp by a wet sidewalk shows as a soft, broad streak in the slabs, never as a clear mirror.
    let slab_lamp = select(0.0,shadow_data.local_options.w*damp*(1.0-pool),paving && wet_slabs());
    let power = smooth_power/(1.0+smooth_power*normal_variance*(1.0-covered))*(1.0-0.55*slab_lamp);
    // Lamp glints and bright reflected sources (F8 "Wet light reflections"); 1 leaves them unboosted.
    let lift = select(1.0,1.0+shadow_data.local_options.w*(0.14+0.48*pool),drainage);
    let light_boost = light.controls.w*lift;
    var local_glint = vec3(0.0);
    if globals.fog_range.w < 0.5 {
        let dry_normal = unit(in.tangent*n.x+in.binormal*n.y+in.normal*n.z);
        // A thin film bridges the fine pores before there is enough depth to
        // mirror distant geometry. Keep its long highlights attached to the
        // road plane, with some of the aggregate tilt visible between pools.
        let wet_gloss = select(0.0,max(pool,smoothstep(0.0,0.35,sheen)),drainage);
        let streak = wet_gloss*(0.32+0.68*night_film);
        // Slabs are smooth and their joints narrow: a lamp in a joint would show as a dotted line.
        let glint_n = mix(shading_normal,unit(in.normal),select(0.52,0.92,paving)*streak*(1.0-pool));
        let mirror = night_film*smoothstep(0.45,0.95,pool);
        *local = local_lights(in.world,dry_normal,globals.camera_pos.xyz-in.world,32.0,glint_n,power,alpha2,0.0,vec2(streak,mirror));
        *local_done = true;
        // Preserve the world-locked breakup of the dry normal between pools.
        let grain = clamp(length(n.xy)*6.0,0.0,1.0);
        let edge = mix(0.78,1.55,fresnel);
        local_glint = (*local).glint * mix(1.0,mix(1.32-0.78*grain,1.20,pool)*edge,streak);
        // Rough and dirty spots of a slab break the lamp up, or it would shine like varnish.
        if paving { local_glint *= mix((0.25+0.85*paving_film)*clamp(3.6*road_luma(tex.rgb)-0.35,0.15,1.3)*(1.0+0.9*slab_lamp),1.0,pool); }
    }
    // The glint is light carried from the emitter, added as linear radiance: decoding it like a surface colour would
    // crush the faint, distant reflections that make a wet street's light streaks.
    let glint_linear = local_glint*water_mask*light_boost*(1.0+0.42*film_cover*night_film);
    // A film darkens asphalt beyond the damp look: the water fills the pores that scatter light.
    var soak = mix(1.0,0.72-0.14*sheen,damp)*(1.0-0.14*film_cover);
    // Bare concrete soaks up more than asphalt, evenly over the slab.
    if paving { soak *= 1.0-0.20*damp; }
    // ... and barely darkens it.
    if road_paint > 0.0 { soak = mix(soak,mix(1.0,0.92,damp),road_paint); }
    // Seen at night the damp asphalt between the pools is nearly black: it only sends lamps back, no even grey.
    var dark = 0.0;
    if !paving && wet_detail() { dark = shadow_data.local_options.w*damp*(1.0-pool)*(1.0-road_paint)*light.water.x; }
    soak *= 1.0-0.50*dark;
    let diffuse = wet_linear(base)*soak*mix(1.0,0.78,pool)*(1.0-reflectance);
    let h = unit(l+v);
    let glint = pow(max(dot(water_n,h),0.0),power)*(power+2.0)/50.0;
    var spec = wet_linear(light.specular.rgb)*glint*q*fresnel*water_mask;
    // A ray or screen march only pays where it could show: a reflection that differs from the fallback by half a
    // unit must move the pixel by 3/255 or more (encoded). Pools, grazing film and dark receivers still trace;
    // faint film on a lit road keeps the fallback: docs/weather-gpu-tuning.md.
    let lit = diffuse+spec+glint_linear;
    let level = max(lit.r,max(lit.g,lit.b));
    let trace = damp*(pow(level+0.5*reflectance*occlusion,1.0/2.2)-pow(level,1.0/2.2)) >= 3.0/255.0;
    if road_environment_path && reflectance > 0.0 {
        let ray = reflect(-unit(globals.camera_pos.xyz-in.world),shading_normal);
        // Resolve the fallback only for misses or partial traced contributions.
        // Only pools trace: the film's ray would follow the road's micro-normal and come out as grain.
        filtered = road_environment_at(in.world,shading_normal,ray,pool,world_footprint,trace,opaque);
    }
    let source = wet_linear(filtered);
    let night_linear = wet_linear(night);
    // Only reflected sources that stay bright at night (lit windows, lamp heads, signs) take the light boost; dim
    // surroundings and a daylit background stay as they are.
    let bright = smoothstep(0.08,0.5,dot(source*sqrt(night_linear),vec3(0.2126,0.7152,0.0722)));
    // The boost makes up for a thin film; no mirror is brighter than what it shows.
    let mirrored = min(mix(1.0,light_boost,bright)*reflectance*occlusion,1.0);
    var env = source*mirrored*select(0.0,1.0,light.reflection.x>0.0);
    env *= 1.0-0.60*dark;
    // Oil on the water film breaks the reflection into thin-film colours (`road_variation.wgsl`).
    if road_oil > 0.0 {
        let film = mix(vec3(1.0), 0.6+0.8*road_thin_film(nv,p), clamp(0.5*road_oil*damp,0.0,0.5));
        spec *= film;
        env *= film;
    }
    // The reflected surroundings are lit by the same night as the road, but a wet surface still reads brighter than
    // the matte asphalt around it: half the night tint (in log terms) on reflections, none on lamp glints.
    let wet = mix(dry*night,wet_encoded((diffuse+spec)*night_linear+env*sqrt(night_linear)+glint_linear),damp);
    return mix(wet,mix(globals.fog_color.rgb,vec3(1.0),0.2),road_haze(p,v.z,q*damp));
}
