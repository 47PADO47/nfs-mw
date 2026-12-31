@group(0) @binding(1) var rt_scene: acceleration_structure;
// `colour`: RGBA8. `normal`: octahedral, see `rt_normal`. `surface`: 1 + normal map layer (0: none), shadow mode in the top four bits.
struct RtVertex { position: vec3<f32>, colour: u32, uv: vec2<f32>, normal: u32, surface: u32 };
@group(0) @binding(2) var<storage,read> rt_vertices: array<RtVertex>;
@group(0) @binding(3) var<storage,read> rt_triangles: array<vec4<u32>>;
@group(0) @binding(4) var rt_textures: texture_2d_array<f32>;
@group(0) @binding(5) var rt_sampler: sampler;
struct RtControl { scene: vec4<u32>, tuning: vec4<f32>, bounce: vec4<f32> };
@group(4) @binding(1) var<uniform> rt_control: RtControl;
// Read-only mirror of `LightCell` in `light_cache.wgsl` (13 u32 words = 52 bytes).
struct RtLightCell {
    key: u32,
    red: u32,
    green: u32,
    blue: u32,
    samples: u32,
    indirect_red: u32,
    indirect_green: u32,
    indirect_blue: u32,
    idle: u32,
    settled_rg: u32,
    settled_bc: u32,
    indirect_rg: u32,
    indirect_b: u32,
};
@group(4) @binding(2) var<storage, read> rt_light_cells: array<RtLightCell>;
// Per TLAS instance: bit 0 baked winding flip, bits 1.. the triangle index where the mesh's second
// (opaque) BLAS geometry starts.
@group(0) @binding(6) var<storage,read> rt_instance: array<vec2<u32>>;
fn rt_triangle_index(custom:u32,instance:u32,geometry:u32,primitive:u32)->u32 {
    return custom+primitive+select(0u,rt_instance[instance].x>>1u,geometry!=0u);
}
// The textures near the camera, read at full detail; `rt_control.scene.z` is the finest side in pixels a ray may read.
// The scene is in group 0 because a draw's new material binds every later group again (`ray_reflections/bindings.rs`).
@group(0) @binding(0) var rt_detail_textures: binding_array<texture_2d<f32>>;

fn rt_normal(bits:u32)->vec3<f32> {
    if bits==0x80008000u { return vec3(0.0); }
    let e=unpack2x16snorm(bits);
    let z=1.0-abs(e.x)-abs(e.y);
    let t=max(-z,0.0);
    return normalize(vec3(e-select(vec2(-t),vec2(t),e>=vec2(0.0)),z));
}
fn rt_tex(triangle:vec4<u32>,bary:vec3<f32>,lod:f32)->vec4<f32> {
    let a=rt_vertices[triangle.x]; let b=rt_vertices[triangle.y]; let c=rt_vertices[triangle.z];
    let uv=a.uv*bary.x+b.uv*bary.y+c.uv*bary.z;
    return rt_sample(triangle.w&65535u,uv,lod);
}
fn rt_sample(layer:u32,uv:vec2<f32>,lod:f32)->vec4<f32> {
    if (layer&32768u)!=0u {
        let slot=layer&32767u; let size=textureDimensions(rt_detail_textures[slot]); let side=f32(max(size.x,size.y));
        let level=max(lod+log2(side/128.0),log2(side/f32(rt_control.scene.z)));
        return textureSampleLevel(rt_detail_textures[slot],rt_sampler,uv,max(level,0.0));
    }
    return textureSampleLevel(rt_textures,rt_sampler,uv,i32(layer),clamp(lod,0.0,7.0));
}
struct RtHitMaterial {
    diffuse_min: vec4<f32>, diffuse_range: vec4<f32>, specular_min: vec4<f32>,
    specular_range: vec4<f32>, params: vec4<f32>, surface: vec4<f32>, live: vec4<f32>
};
@group(0) @binding(7) var<storage,read> rt_materials: array<RtHitMaterial>;
fn rt_linear(c:vec3<f32>)->vec3<f32> {
    let v=max(c,vec3(0.0)); return select(pow((v+0.055)/1.055,vec3(2.4)),v/12.92,v<=vec3(0.04045));
}
fn rt_encoded(c:vec3<f32>)->vec3<f32> {
    let v=max(c,vec3(0.0)); return select(1.055*pow(v,vec3(1.0/2.4))-0.055,12.92*v,v<=vec3(0.0031308));
}
fn rt_to_light(c:vec3<f32>)->vec3<f32> { return pow(max(c,vec3<f32>(0.0)),vec3<f32>(2.2)); }
fn rt_to_display(c:vec3<f32>)->vec3<f32> { return pow(max(c,vec3<f32>(0.0)),vec3<f32>(1.0/2.2)); }
// Matches `open_light` in `bounce_open.wgsl` so cached indirect light converts to the same ambient factor as the
// main screen pass (`bounce_denoise.wgsl`).
fn rt_open_light(normal:vec3<f32>,ambient:vec3<f32>,direct:vec3<f32>,night:vec3<f32>,sun_z:f32)->vec3<f32> {
    let sky=rt_to_light(ambient*night);
    let sun=direct*max(sun_z,0.0);
    let shaded=0.5*ambient*night;
    let without=rt_to_light(shaded);
    let ground=without+(rt_to_light(shaded+0.5*sun*night)-without)*(0.3*rt_control.bounce.z);
    return 0.75*mix(ground,sky,clamp(normal.z*0.5+0.5,0.0,1.0));
}
fn rt_cached_bounce_sample(point:vec3<f32>,normal:vec3<f32>,ambient:vec3<f32>,direct:vec3<f32>,night:vec3<f32>,sun_z:f32)->vec4<f32> {
    if (rt_control.scene.w&2u)==0u || rt_control.bounce.x<=0.0 { return vec4<f32>(1.0,1.0,1.0,0.0); }
    let size=cell_size(point,globals.camera_pos.xyz);
    let addr=cell_address(point,normal,size);
    let last=arrayLength(&rt_light_cells)-1u;
    var at=NO_CELL;
    for (var i=0u; i<CACHE_PROBES; i++) {
        let slot=(addr.x+i)&last;
        if rt_light_cells[slot].key==addr.y { at=slot; break; }
    }
    if at==NO_CELL { return vec4<f32>(1.0,1.0,1.0,0.0); }
    let count=unpack2x16float(rt_light_cells[at].settled_bc).y;
    if count<=4.0 { return vec4<f32>(1.0,1.0,1.0,0.0); }
    let indirect=vec3<f32>(
        unpack2x16float(rt_light_cells[at].indirect_rg),
        unpack2x16float(rt_light_cells[at].indirect_b).x,
    );
    let floor_light=rt_to_light(vec3<f32>(0.14));
    let open=rt_open_light(normal,ambient,direct,night,sun_z);
    let ratio=rt_to_display((indirect+floor_light)/(open+floor_light));
    let bounded=clamp(ratio,vec3<f32>(rt_control.bounce.y),vec3<f32>(6.0));
    let confidence=clamp((count-4.0)/(SETTLED-4.0),0.0,1.0);
    return vec4<f32>(mix(vec3<f32>(1.0),bounded,rt_control.bounce.x*confidence),1.0);
}
fn rt_cached_bounce(point:vec3<f32>,normal:vec3<f32>,ambient:vec3<f32>,direct:vec3<f32>,night:vec3<f32>,sun_z:f32)->vec3<f32> {
    return rt_cached_bounce_sample(point,normal,ambient,direct,night,sun_z).rgb;
}
fn rt_shadow_hit(origin:vec3<f32>,ray:vec3<f32>,max_t:f32)->bool {
    var query:ray_query;
    rayQueryInitialize(&query,rt_scene,RayDesc(4u,3u,0.01,max_t,origin,ray));
    while rayQueryProceed(&query) {
        let candidate=rayQueryGetCandidateIntersection(&query);
        let t=rt_triangles[rt_triangle_index(candidate.instance_custom_data,candidate.instance_index,candidate.geometry_index,candidate.primitive_index)];
        if (rt_vertices[t.x].surface>>28u)==6u { continue; }
        let bary=vec3<f32>(1.0-candidate.barycentrics.x-candidate.barycentrics.y,candidate.barycentrics);
        if rt_tex(t,bary,1.0).a<0.5 { continue; }
        rayQueryConfirmIntersection(&query);
    }
    return rayQueryGetCommittedIntersection(&query).kind!=0u;
}
fn rt_lamp_occluded(origin:vec3<f32>,ray:vec3<f32>,max_t:f32)->bool {
    return rt_shadow_hit(origin,ray,max_t);
}
// Sun visibility at a reflection hit: hardware shadow ray when path tracing is active and the TLAS is complete,
// otherwise the shadow-map capture path.
fn rt_sun_visibility(position:vec3<f32>,n:vec3<f32>,plane_n:vec3<f32>,cutout:bool,sun_colour:vec3<f32>)->f32 {
    let sun_raw=-globals.light_dir.xyz;
    let sun_len=length(sun_raw);
    if sun_len<=1e-6 { return 0.0; }
    let sun=sun_raw/sun_len;
    if (rt_control.scene.w&1u)==0u || rt_control.scene.y==0u {
        return max(dot(n,sun),0.0)*capture_sun_visibility(position,n);
    }
    let towards=dot(n,sun);
    let through=cutout && towards<0.0;
    let facing=towards*select(1.0,-0.6,through);
    if facing<=0.0 || all(sun_colour<=vec3<f32>(0.0)) { return 0.0; }
    // `n` may face away from the ray; the sun ray starts on the sun's side of a two-sided cutout.
    let behind=cutout && dot(plane_n,sun)<0.0;
    let origin=position+select(plane_n,-plane_n,behind)*0.015;
    return select(0.0,facing,!rt_shadow_hit(origin,sun,300.0));
}
struct RtSurface {
    base: vec3<f32>,
    spec_tint: vec3<f32>,
    next_origin: vec3<f32>,
    next_ray: vec3<f32>,
    roughness: f32,
    passive: bool,
    linear_mix: bool,
    trans_tint: vec3<f32>,
    trans_origin: vec3<f32>,
};
fn rt_glossy_surface(m:RtHitMaterial,tex:vec4<f32>,colour:vec4<f32>,n:vec3<f32>,plane_n:vec3<f32>,v:vec3<f32>,position:vec3<f32>,cutout:bool,can_bounce:bool)->RtSurface {
    let facing=clamp(dot(n,v),0.0,1.0);
    let diffuse=max(m.diffuse_min+m.diffuse_range*facing,vec4(0.0));
    let occlusion=clamp(2.0*colour.r,0.0,1.0);
    let enhanced=m.surface.w>0.5 && shadow_data.environment.w>0.5;
    let kind=select(0u,u32(m.surface.w+0.1),enhanced);
    let roughness=select(0.15,m.surface.x,enhanced);
    let refl_dir=reflect(-v,n);
    let refl_origin=position+plane_n*0.02;
    let passive=m.surface.w<11.5;
    // With path tracing a pane of glass reflects by its angle and shows what is behind it.
    let pane=kind==6u && (rt_control.scene.w&1u)!=0u;
    var fresnel=vec3(0.0);
    var spec_weight=vec3(0.0);
    var trace_next=false;
    var env=vec3(0.0);
    var reflected=vec3(0.0);
    if kind!=10u {
        var f0=select(vec3(0.04),vec3(0.025),kind==9u);
        if kind==5u || kind==11u {
            let albedo=select(tex.rgb*diffuse.rgb,tex.rgb,kind==11u);
            f0=clamp(mix(vec3(0.65),rt_linear(albedo),select(0.35,0.60,kind==11u)),vec3(0.06),vec3(0.95));
        }
        fresnel=f0+(max(vec3(1.0-roughness),f0)-f0)*pow(1.0-facing,5.0);
        if pane { fresnel=vec3<f32>(0.04+0.96*pow(1.0-facing,5.0)); }
        let intensity=select(1.0,m.surface.z,enhanced);
        spec_weight=fresnel*intensity*occlusion*select(diffuse.a,1.0,pane);
        let peak=max(spec_weight.r,max(spec_weight.g,spec_weight.b));
        trace_next=can_bounce && enhanced && roughness<0.30 && peak>=0.03;
        if !trace_next {
            env=rt_hit_environment(position,refl_dir,roughness);
            reflected=rt_encoded(rt_linear(env)*spec_weight);
        }
        // Conductors have no diffuse lobe, so do not waste shadow samples on one.
        if kind==5u || kind==11u {
            if trace_next {
                return RtSurface(vec3(0.0),spec_weight,refl_origin,refl_dir,roughness,passive,true,vec3(0.0),position);
            }
            return RtSurface(reflected,vec3(0.0),refl_origin,refl_dir,roughness,passive,true,vec3(0.0),position);
        }
    }
    let ambient=select(vec3(0.35),globals.surface_ambient.rgb*globals.fog_color.w,globals.surface_ambient.w>0.5);
    let sun_colour=select(vec3(0.65),globals.surface_diffuse.rgb,globals.surface_ambient.w>0.5);
    let sun=rt_sun_visibility(position,n,plane_n,false,sun_colour);
    let base=rt_body_lit(tex.rgb*diffuse.rgb*(ambient+sun_colour*sun)*occlusion,tex.rgb*diffuse.rgb*occlusion,position,n,sun);
    var out:vec3<f32>;
    var tint=vec3<f32>(0.0);
    var linear_mix=true;
    var trans_tint=vec3<f32>(0.0);
    var trans_origin=position;
    if kind==10u { out=base; }
    else if kind==6u {
        out=base*0.25+select(reflected,vec3(0.0),trace_next);
        // With path tracing a see-through pane also lets the light behind it through.
        if pane && cutout {
            let opacity=clamp(tex.a*diffuse.a,0.0,1.0);
            let gf=fresnel.r;
            let through=(1.0-gf)*(1.0-opacity);
            let tint_rgb=mix(vec3<f32>(1.0),clamp(rt_linear(tex.rgb*diffuse.rgb)*1.5,vec3<f32>(0.25),vec3<f32>(1.0)),opacity*0.5);
            trans_tint=tint_rgb*through;
            trans_origin=position-plane_n*0.02;
            out=base*(0.25*opacity*(1.0-gf))+select(reflected,vec3(0.0),trace_next);
        }
        tint=select(vec3(0.0),spec_weight,trace_next);
    } else if enhanced {
        out=base*(1.0-max(fresnel.r,max(fresnel.g,fresnel.b)))+select(reflected,vec3(0.0),trace_next);
        tint=select(vec3(0.0),spec_weight,trace_next);
    } else {
        let gain=max(m.params.y+m.params.z*pow(facing,m.params.w),0.0)*0.5*diffuse.a;
        let legacy_weight=vec3(gain*occlusion);
        let legacy_bounce=can_bounce && gain*occlusion>=0.03;
        if legacy_bounce {
            out=base;
            tint=legacy_weight;
            linear_mix=false;
        } else {
            out=base+env*legacy_weight;
        }
    }
    if (rt_control.scene.w&1u)!=0u && m.surface.w>11.5 && m.surface.w<=14.5 {
        out+=rt_glossy_emission(m.surface.w,tex.rgb,saturate(rt_control.bounce.w));
    }
    return RtSurface(out,tint,refl_origin,refl_dir,roughness,passive,linear_mix,trans_tint,trans_origin);
}
fn rt_trace_geometry(origin:vec3<f32>,ray:vec3<f32>,range:f32,skip_glass:bool)->RayIntersection {
    var query:ray_query;
    // Force no-opaque (2): every candidate, including the opaque geometry, takes the sidedness,
    // live-material and alpha tests below.
    rayQueryInitialize(&query,rt_scene,RayDesc(2u,1u,0.025,range,origin,ray));
    while rayQueryProceed(&query) {
        let candidate=rayQueryGetCandidateIntersection(&query);
        let triangle=rt_triangles[rt_triangle_index(candidate.instance_custom_data,candidate.instance_index,candidate.geometry_index,candidate.primitive_index)];
        if (triangle.w&(1u<<25u))!=0u {
            // Match raster sidedness in object space. A mirrored transform cancels
            // raster winding reversal; only the explicit baked-winding flag remains.
            let a=rt_vertices[triangle.x].position;
            let b=rt_vertices[triangle.y].position;
            let c=rt_vertices[triangle.z].position;
            let local_ray=candidate.world_to_object*vec4(ray,0.0);
            let front=dot(cross(b-a,c-a),local_ray)<0.0;
            if front==((rt_instance[candidate.instance_index].x&1u)!=0u) { continue; }
        }
        let family=((triangle.w>>16u)&255u)|((triangle.w>>26u)<<8u);
        if family>=5u && rt_materials[family-5u].live.x<0.5 { continue; }
        let bary=vec3(1.0-candidate.barycentrics.x-candidate.barycentrics.y,candidate.barycentrics);
        if (triangle.w&(1u<<24u))!=0u {
            if (rt_vertices[triangle.x].surface>>28u)==6u {
                // Without paint response no pane is shaded as glass (`rt_glossy_surface`): leave it out, or it is opaque paint.
                if skip_glass || (rt_control.scene.w&1u)==0u || shadow_data.environment.w<=0.5 { continue; }
            } else if rt_tex(triangle,bary,0.0).a<0.5 { continue; }
        }
        rayQueryConfirmIntersection(&query);
    }
    return rayQueryGetCommittedIntersection(&query);
}
fn rt_shade_hit(hit:RayIntersection,origin:vec3<f32>,ray:vec3<f32>,can_bounce:bool)->RtSurface {
    let position=origin+ray*hit.t;
    let triangle=rt_triangles[rt_triangle_index(hit.instance_custom_data,hit.instance_index,hit.geometry_index,hit.primitive_index)];
    let bary=vec3(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let a=rt_vertices[triangle.x]; let b=rt_vertices[triangle.y]; let c=rt_vertices[triangle.z];
    let colour=unpack4x8unorm(a.colour)*bary.x+unpack4x8unorm(b.colour)*bary.y+unpack4x8unorm(c.colour)*bary.z;
    var local_n=rt_normal(a.normal)*bary.x+rt_normal(b.normal)*bary.y+rt_normal(c.normal)*bary.z;
    let lod=log2(max(hit.t*0.004,0.0001));
    let normal_map=a.surface&0x0fffffffu;
    if normal_map!=0u {
        let uv=a.uv*bary.x+b.uv*bary.y+c.uv*bary.z;
        let bump=rt_sample(normal_map-1u,uv,lod).rgb*2.0-vec3(1.0);
        let du=b.uv-a.uv; let dv=c.uv-a.uv;
        let determinant=du.x*dv.y-du.y*dv.x;
        if abs(determinant)>1e-8 && dot(local_n,local_n)>1e-8 {
            let n0=normalize(local_n);
            let raw=((b.position-a.position)*dv.y-(c.position-a.position)*du.y)/determinant;
            let orthogonal=raw-n0*dot(raw,n0);
            if dot(orthogonal,orthogonal)>1e-8 {
                let tangent=normalize(orthogonal);
                let bitangent=cross(n0,tangent)*sign(determinant);
                local_n=tangent*bump.x+bitangent*bump.y+n0*bump.z;
            }
        }
    }
    var n=normalize(transpose(mat3x3(hit.world_to_object[0],hit.world_to_object[1],hit.world_to_object[2]))*local_n);
    if (rt_control.scene.w&1u)!=0u && (triangle.w&(1u<<25u))==0u && dot(n,ray)>0.0 { n=-n; }
    let plane=transpose(mat3x3(hit.world_to_object[0],hit.world_to_object[1],hit.world_to_object[2]))*cross(b.position-a.position,c.position-a.position);
    let plane_len=length(plane);
    var plane_n=select(n,plane/max(plane_len,1e-12),plane_len>1e-12);
    plane_n=select(plane_n,-plane_n,dot(plane_n,ray)>0.0);
    let tex=rt_tex(triangle,bary,lod);
    let kind=((triangle.w>>16u)&255u)|((triangle.w>>26u)<<8u);
    if kind>=5u {
        let body=rt_materials[kind-5u];
        return rt_glossy_surface(body,tex,colour,n,plane_n,-ray,position,(triangle.w&(1u<<24u))!=0u,can_bounce);
    }
    let path_lit=(rt_control.scene.w&1u)!=0u;
    let night=mix(vec3<f32>(1.0),vec3<f32>(0.30,0.35,0.45),saturate(rt_control.bounce.w));
    let lit_pos=position+plane_n*0.015;
    var radiance=2.0*tex.rgb*colour.rgb;
    if kind!=0u && kind<5u {
        let ambient=select(vec3(0.35),globals.surface_ambient.rgb*globals.fog_color.w,globals.surface_ambient.w>0.5);
        let diffuse=select(vec3(0.65),globals.surface_diffuse.rgb,globals.surface_ambient.w>0.5);
        let sun_amount=rt_sun_visibility(position,n,plane_n,(triangle.w&(1u<<24u))!=0u,diffuse);
        if path_lit {
            let base_ambient=select(vec3(0.35),globals.surface_ambient.rgb,globals.surface_ambient.w>0.5);
            let sun_raw=-globals.light_dir.xyz;
            let sun_len=length(sun_raw);
            let sun_z=select(0.0,sun_raw.z/max(sun_len,1e-6),sun_len>1e-6);
            let bounce_factor=rt_cached_bounce(lit_pos,plane_n,base_ambient,diffuse,night,sun_z);
            radiance=2.0*tex.rgb*(ambient*colour.rgb*bounce_factor+diffuse*sun_amount)*night
                +tex.rgb*rt_local_lighting(lit_pos,n);
        } else if kind<4u {
            radiance=2.0*tex.rgb*(ambient*colour.rgb+diffuse*sun_amount);
            radiance=rt_hit_lit(radiance,tex.rgb,position,n);
        } else {
            radiance=rt_hit_lit(radiance,tex.rgb,position,n);
        }
    } else if kind==0u {
        if path_lit {
            radiance=radiance*night+tex.rgb*rt_local_lighting(lit_pos,n);
        } else {
            radiance=rt_hit_lit(radiance,tex.rgb,position,n);
        }
    }
    if kind==3u {
        let power=bitcast<f32>(rt_instance[hit.instance_index].y);
        let distance=length(position-globals.camera_pos.xyz);
        let transmission=1.0-saturate((distance-globals.fog_range.x)/max(globals.fog_range.y-globals.fog_range.x,0.001));
        radiance+=tex.rgb*tex.a*power*transmission;
    }
    var spec_tint=vec3<f32>(0.0);
    var next_ray=reflect(ray,n);
    var roughness=0.08;
    if kind==4u && path_lit {
        let wp0=hit.object_to_world*vec4<f32>(a.position,1.0);
        let wp1=hit.object_to_world*vec4<f32>(b.position,1.0);
        let wp2=hit.object_to_world*vec4<f32>(c.position,1.0);
        let win_glow=rt_window_emission(wp0,wp1,wp2,a.uv,b.uv,c.uv,tex,saturate(rt_control.bounce.w),(rt_control.scene.w&4u)!=0u);
        if can_bounce && tex.a>0.05 {
            let edge=1.0-clamp(abs(dot(ray,plane_n)),0.0,1.0);
            let fresnel=(0.12+0.32*edge*edge*edge)*tex.a;
            if fresnel>=0.03 {
                radiance=radiance*(1.0-fresnel)+win_glow;
                spec_tint=vec3<f32>(fresnel);
                next_ray=reflect(ray,plane_n);
                roughness=0.06;
            } else {
                radiance+=win_glow;
            }
        } else {
            radiance+=win_glow;
        }
    } else if kind==1u && can_bounce && normal_map!=0u && plane_n.z>0.85 && globals.water.x>0.05 {
        // Secondary bounce off wet asphalt during rain: mirrors nearby cars, lamps and facades onto car flanks.
        let nv=clamp(dot(n,-ray),0.0,1.0);
        let wet_fresnel=(0.02+0.98*pow(1.0-nv,5.0))*saturate(globals.water.x);
        if wet_fresnel>=0.03 {
            radiance*=1.0-wet_fresnel;
            spec_tint=vec3<f32>(wet_fresnel);
            roughness=0.08;
        }
    }
    return RtSurface(radiance,spec_tint,position+plane_n*0.02,next_ray,roughness,false,true,vec3(0.0),position);
}
struct RtHit { radiance: vec3<f32>, position: vec3<f32>, distance: f32, found: bool, passive_body: bool };
const MAX_SPEC_BOUNCES = 3u;
fn trace_environment(world:vec3<f32>,normal:vec3<f32>,ray:vec3<f32>,bias:f32,range:f32)->RtHit {
    let path_lit=(rt_control.scene.w&1u)!=0u;
    let max_bounces=select(1u,clamp((rt_control.scene.w>>8u)&15u,1u,MAX_SPEC_BOUNCES),path_lit);
    var base_stack:array<vec3<f32>,3>;
    var tint_stack:array<vec3<f32>,3>;
    var lin_stack:array<bool,3>;
    var cur_origin=world+normal*bias;
    var cur_ray=ray;
    var cur_range=range;
    var cur_roughness=0.08;
    var first_pos=world;
    var first_dist=0.0;
    var first_passive=false;
    var first_screen=vec4<f32>(0.0);
    var depth=0u;
    var tail=vec3<f32>(0.0);
    var trans_pending=false;
    var trans_slot=0u;
    var trans_origin=world;
    var trans_ray=ray;
    var trans_range=range;
    var trans_tint=vec3<f32>(0.0);
    for (var b=0u; b<max_bounces; b++) {
        let hit=rt_trace_geometry(cur_origin,cur_ray,cur_range,false);
        if hit.kind==0u {
            if b==0u { return RtHit(vec3(0.0),world,0.0,false,false); }
            tail=rt_hit_environment(cur_origin,cur_ray,cur_roughness);
            break;
        }
        let position=cur_origin+cur_ray*hit.t;
        if b==0u {
            first_pos=position;
            first_dist=hit.t;
            // An exact current-frame raster hit already contains its complete material and lighting.
            // Resolve it before texture/normal/shadow work that would be overwritten by screen reuse.
            first_screen=rt_screen_radiance(position);
            if first_screen.w>=1.0 { return RtHit(first_screen.rgb,position,hit.t,true,false); }
        }
        let surf=rt_shade_hit(hit,cur_origin,cur_ray,path_lit && (b+1u)<max_bounces);
        if b==0u { first_passive=surf.passive; }
        base_stack[b]=surf.base;
        tint_stack[b]=surf.spec_tint;
        lin_stack[b]=surf.linear_mix;
        if !trans_pending && any(surf.trans_tint>vec3<f32>(0.01)) {
            trans_pending=true;
            trans_slot=b;
            trans_origin=surf.trans_origin;
            trans_ray=cur_ray;
            trans_range=max(cur_range-hit.t,4.0);
            trans_tint=surf.trans_tint;
        }
        depth=b+1u;
        if all(surf.spec_tint<=vec3<f32>(0.0)) {
            tail=vec3<f32>(0.0);
            break;
        }
        cur_origin=surf.next_origin;
        cur_ray=surf.next_ray;
        cur_roughness=surf.roughness;
        cur_range=max(cur_range-hit.t,4.0);
    }
    if trans_pending {
        let through_hit=rt_trace_geometry(trans_origin,trans_ray,trans_range,true);
        var behind=rt_hit_environment(trans_origin,trans_ray,0.0);
        if through_hit.kind!=0u {
            behind=rt_shade_hit(through_hit,trans_origin,trans_ray,false).base;
        }
        base_stack[trans_slot]=rt_encoded(rt_linear(base_stack[trans_slot])+rt_linear(behind)*trans_tint);
    }
    for (var i=depth; i>0u; i--) {
        let k=i-1u;
        if any(tint_stack[k]>vec3<f32>(0.0)) {
            if lin_stack[k] {
                tail=base_stack[k]+rt_encoded(rt_linear(tail)*tint_stack[k]);
            } else {
                tail=base_stack[k]+tail*tint_stack[k];
            }
        } else {
            tail=base_stack[k];
        }
    }
    return RtHit(mix(tail,first_screen.rgb,first_screen.w),first_pos,first_dist,true,first_passive);
}
