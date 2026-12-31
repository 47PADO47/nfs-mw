// One geometry ray for sharp car reflections. Rough lobes retain their filtered probe.
fn sharp_environment(world:vec3<f32>,normal:vec3<f32>,direction:vec3<f32>,probe:vec3<f32>)->vec3<f32> {
    let fallback=env_lights(env_scale*probe);
    let turn=length(fwidth(normal));
    let bend=turn/max(length(fwidth(world)),1e-6);
    if material.lighting.x > 0.5 { return fallback; }
    // Preserve the reconstructed Original PC response and its optional SSR setting.
    if material.specular_min.w>0.5 { return fallback; }
    if globals.fog_range.w>0.5 || rt_control.scene.x==0u || rt_control.tuning.z<=0.0 { return fallback; }
    let ray=normalize(direction);
    // A pixel on a bent panel sees a wide cone: its own angle and twice the turn of the panel. Read the textures it
    // hits that coarsely, or they shimmer. The hit allows for 0.004 already.
    if rt_part(RT_CARS) && !rt_paths() { rt_spread=clamp((0.001+2.0*turn)/0.004,1.0,48.0); }
    let result=trace_environment(world,normal,ray,0.015,rt_control.tuning.w);
    // A bent panel mirrors like a convex mirror: the image stands close behind it, however far the object is.
    let reach=result.distance;
    rt_guide=vec4(reach/(1.0+2.0*bend*reach),-1.0,0.0,1.0);
    // The night boost of bright paint reflections (`env_lights`) would make neon outshine the sign it comes from.
    let card=result.card*0.6;
    if !result.found { return fallback+env_lights(env_scale*card); }
    // Consistent hit shading on and off screen avoids a visibility-dependent lighting switch. At night a mirrored lamp
    // or lit window may exceed white, so it can bloom.
    let fade=1.0-smoothstep(rt_control.tuning.w*0.65,rt_control.tuning.w,result.distance);
    let ceiling=mix(1.0,4.0,saturate(shadow_data.local_options.w));
    let hit=clamp(result.radiance+card,vec3(0.0),vec3(ceiling));
    let weight=fade*rt_control.tuning.z;
    // A non-emitting vehicle surface has already been lit. Keep its contribution
    // separate from the probe's exposure and the luminance-based lamp boost.
    if result.passive_body && shadow_data.car_night.z>0.5 && paint_night>0.0 {
        return mix(fallback,hit,weight);
    }
    return env_lights(env_scale*mix(probe,hit,weight));
}

// Car paint takes the light of what it mirrors as it is.
fn rt_own_light(c:vec3<f32>)->vec3<f32> { return c; }

// A hit lit as the world is: the night tint over the sun and ambient light, then the local lamps on the albedo
// (`scene.wgsl`). Emission is added after this, untinted.
fn rt_hit_lit(lit:vec3<f32>,albedo:vec3<f32>,position:vec3<f32>,n:vec3<f32>)->vec3<f32> {
    if shadow_data.car_night.z<0.5 { return lit; }
    return lit*mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w)+albedo*local_lighting(position,n);
}

// Use the vehicle rig rather than the road's daylight ambient on secondary body hits.
fn rt_body_lit(lit:vec3<f32>,albedo:vec3<f32>,position:vec3<f32>,n:vec3<f32>,sun:f32)->vec3<f32> {
    let night=saturate(shadow_data.local_options.w);
    let path_lit=rt_paths();
    if night<=0.0 || shadow_data.car_night.z<0.5 {
        if path_lit {
            let tint=mix(vec3<f32>(1.0),vec3<f32>(0.30,0.35,0.45),saturate(rt_control.bounce.w));
            return lit*tint+albedo*rt_local_lighting(position+n*0.015,n);
        }
        return lit;
    }
    var fill=rig.ambient.xyz;
    if shadow_data.environment.x>0.5 {
        fill+=environment_light(n);
    } else {
        for(var i=1;i<3;i++) {
            fill+=saturate(dot(n,rig.to_light[i].xyz)+0.1)*rig.color[i].xyz;
        }
    }
    let source=albedo*(fill+rig.color[0].xyz*sun);
    if path_lit {
        return mix(lit,source,night)*mix(vec3<f32>(1.0),vec3<f32>(0.30,0.35,0.45),night)+albedo*rt_local_lighting(position+n*0.015,n);
    }
    return rt_hit_lit(mix(lit,source,night),albedo,position,n);
}

// Sharp geometry was evaluated once before the material's roughness filtering.
fn hybrid_environment(world:vec3<f32>,normal:vec3<f32>,direction:vec3<f32>,fallback:vec3<f32>)->vec3<f32> {
    if material.lighting.x > 0.5 { return fallback; }
    if material.specular_min.w>0.5 { return screen_environment(world,normal,direction,fallback); }
    return fallback;
}

// Secondary glossy hits use the existing probe rather than recursively tracing a mirror.
// Cars keep their independent hit shading; road redraws can reuse exact current pixels.
fn rt_screen_radiance(position:vec3<f32>)->vec4<f32> { return vec4(0.0); }
// The hit's own reflection, dimmed as the raster dims it at night (the receiver's `env_scale` is not applied here: the
// receiver scales the whole hit once). Without this a mirrored glossy surface glows brighter than the surface itself.
fn rt_hit_environment(position:vec3<f32>,direction:vec3<f32>,roughness:f32)->vec3<f32> {
    let ray=probe_direction(position,direction,roughness);
    let sharp=textureSampleLevel(env_map,env_sampler,ray,0.0).rgb;
    let level=roughness*f32(textureNumLevels(filtered_environment)-1u);
    let filtered=textureSampleLevel(filtered_environment,env_sampler,ray,level).rgb;
    let env=mix(sharp,filtered,smoothstep(0.12,0.5,roughness));
    if shadow_data.car_night.z<0.5 { return env; }
    let night=saturate(shadow_data.local_options.w);
    let dim=select(1.0,mix(1.0,0.12,night),abs(local_probe.origin.w)<0.5);
    return env*sqrt(mix(vec3(1.0),vec3(0.30,0.35,0.45),night))*dim;
}

// World-space indirect lighting for transparent car glass drawn outside the depth prepass (it cannot read
// `bounce_map`, which belongs to the opaque surface behind the pane). Uses a settled light-cache cell when present,
// or one deterministic hemisphere probe ray when the pane floats in open air above the road.
fn rt_transparent_bounce(world:vec3<f32>,normal:vec3<f32>)->vec3<f32> {
    if !rt_paths() || rt_control.bounce.x<=0.0 { return vec3<f32>(1.0); }
    let ambient=select(vec3<f32>(0.35),globals.surface_ambient.rgb,globals.surface_ambient.w>0.5);
    let diffuse=select(vec3<f32>(0.65),globals.surface_diffuse.rgb,globals.surface_ambient.w>0.5);
    let night=mix(vec3<f32>(1.0),vec3<f32>(0.30,0.35,0.45),saturate(rt_control.bounce.w));
    let sun_raw=-globals.light_dir.xyz;
    let sun_len=length(sun_raw);
    let sun_z=select(0.0,sun_raw.z/max(sun_len,1e-6),sun_len>1e-6);
    let cached=rt_cached_bounce_sample(world+normal*0.015,normal,ambient,diffuse,night,sun_z);
    if cached.w>0.5 { return cached.rgb; }
    if rt_control.scene.y==0u { return vec3<f32>(1.0); }
    let probe_origin=world+normal*0.02;
    let probe_dir=normalize(normal+vec3<f32>(0.0,0.0,0.35));
    let hit=rt_trace_geometry(probe_origin,probe_dir,40.0,true);
    if hit.kind==0u { return vec3<f32>(1.0); }
    let t=rt_triangles[rt_triangle_index(hit.instance_custom_data,hit.instance_index,hit.geometry_index,hit.primitive_index)];
    let a=rt_vertices[t.x]; let b=rt_vertices[t.y]; let c=rt_vertices[t.z];
    let bary=vec3<f32>(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let col=(unpack4x8unorm(a.colour)*bary.x+unpack4x8unorm(b.colour)*bary.y+unpack4x8unorm(c.colour)*bary.z).rgb;
    let tex=rt_tex(t,bary,3.0).rgb;
    let kind=((t.w>>16u)&255u)|((t.w>>26u)<<8u);
    var rad=2.0*tex*col*night;
    if kind>0u && kind<5u {
        let p=transpose(mat3x3<f32>(hit.world_to_object[0],hit.world_to_object[1],hit.world_to_object[2]))*cross(b.position-a.position,c.position-a.position);
        var hn=select(vec3<f32>(0.0,0.0,1.0),normalize(p),dot(p,p)>1e-24);
        hn=select(hn,-hn,dot(hn,probe_dir)>0.0);
        let sun_v=rt_sun_visibility(probe_origin+probe_dir*hit.t,hn,hn,(t.w&(1u<<24u))!=0u,diffuse);
        rad=2.0*tex*(ambient*col+diffuse*sun_v)*night;
    }
    let floor_light=rt_to_light(vec3<f32>(0.14));
    let open=rt_open_light(normal,ambient,diffuse,night,sun_z);
    let ratio=rt_to_display((rt_to_light(rad)+floor_light)/(open+floor_light));
    let bounded=clamp(ratio,vec3<f32>(rt_control.bounce.y),vec3<f32>(3.0));
    return mix(vec3<f32>(1.0),bounded,rt_control.bounce.x);
}
