@group(0) @binding(1) var rt_scene: acceleration_structure;
// `colour`: RGBA8. `normal`: octahedral, see `rt_normal`. `surface`: 1 + normal map layer (0: none), shadow mode in the top four bits.
struct RtVertex { position: vec3<f32>, colour: u32, uv: vec2<f32>, normal: u32, surface: u32 };
@group(0) @binding(2) var<storage,read> rt_vertices: array<RtVertex>;
@group(0) @binding(3) var<storage,read> rt_triangles: array<vec4<u32>>;
@group(0) @binding(4) var rt_textures: texture_2d_array<f32>;
@group(0) @binding(5) var rt_sampler: sampler;
struct RtControl { scene: vec4<u32>, tuning: vec4<f32>, bounce: vec4<f32> };
@group(4) @binding(1) var<uniform> rt_control: RtControl;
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
fn rt_glossy_hit(m:RtHitMaterial,tex:vec3<f32>,colour:vec4<f32>,n:vec3<f32>,v:vec3<f32>,position:vec3<f32>)->vec3<f32> {
    let facing=clamp(dot(n,v),0.0,1.0);
    let diffuse=max(m.diffuse_min+m.diffuse_range*facing,vec4(0.0));
    let occlusion=clamp(2.0*colour.r,0.0,1.0);
    let enhanced=m.surface.w>0.5 && shadow_data.environment.w>0.5;
    let kind=select(0u,u32(m.surface.w+0.1),enhanced);
    let roughness=select(0.15,m.surface.x,enhanced);
    var env=vec3(0.0); var reflected=vec3(0.0); var fresnel=vec3(0.0);
    if kind!=10u {
        env=rt_hit_environment(position,reflect(-v,n),roughness);
        var f0=select(vec3(0.04),vec3(0.025),kind==9u);
        if kind==5u || kind==11u {
            let albedo=select(tex*diffuse.rgb,tex,kind==11u);
            f0=clamp(mix(vec3(0.65),rt_linear(albedo),select(0.35,0.60,kind==11u)),vec3(0.06),vec3(0.95));
        }
        fresnel=f0+(max(vec3(1.0-roughness),f0)-f0)*pow(1.0-facing,5.0);
        let intensity=select(1.0,m.surface.z,enhanced);
        reflected=rt_encoded(rt_linear(env)*fresnel*intensity*occlusion*diffuse.a);
        // Conductors have no diffuse lobe, so do not waste shadow samples on one.
        if kind==5u || kind==11u { return reflected; }
    }
    let ambient=select(vec3(0.35),globals.surface_ambient.rgb*globals.fog_color.w,globals.surface_ambient.w>0.5);
    let sun_colour=select(vec3(0.65),globals.surface_diffuse.rgb,globals.surface_ambient.w>0.5);
    let sun=max(dot(n,-globals.light_dir.xyz),0.0)*capture_sun_visibility(position,n);
    let base=rt_body_lit(tex*diffuse.rgb*(ambient+sun_colour*sun)*occlusion,tex*diffuse.rgb*occlusion,position,n,sun);
    if kind==10u { return base; }
    if kind==6u { return base*0.25+reflected; }
    if enhanced { return base*(1.0-max(fresnel.r,max(fresnel.g,fresnel.b)))+reflected; }
    let gain=max(m.params.y+m.params.z*pow(facing,m.params.w),0.0)*0.5*diffuse.a;
    return base+env*gain*occlusion;
}
// The families from here on are glossy materials. The one before it is world glazing: painted scenery that lit rooms
// shine through.
const RT_GLOSSY=5u;
const RT_GLASS=4u;
// The room glow of a pane, from the triangle's own texture mapping.
fn rt_window(a:RtVertex,b:RtVertex,c:RtVertex,bary:vec3<f32>,to_world:mat4x3<f32>,tex:vec4<f32>)->vec3<f32> {
    let night=shadow_data.local_options.w;
    if night<=0.0 || globals.camera_right.w<=0.5 { return vec3(0.0); }
    let e1=b.position-a.position; let e2=c.position-a.position;
    let d1=b.uv-a.uv; let d2=c.uv-a.uv;
    let det=d1.x*d2.y-d1.y*d2.x;
    if abs(det)<1e-12 { return vec3(0.0); }
    let du=(e1*d2.y-e2*d1.y)/det; let dv=(e2*d1.x-e1*d2.x)/det;
    let origin=to_world*vec4(a.position-du*a.uv.x-dv*a.uv.y,1.0);
    let uv=a.uv*bary.x+b.uv*bary.y+c.uv*bary.z;
    return room_glow(room_light(origin,uv),tex,night);
}
@group(4) @binding(2) var rt_mirror: texture_storage_2d<rgba16float, write>;
// The guide of this pixel's reflection (`ray_guide.wgsl`). A ray into the open sky counts as very far.
var<private> rt_guide: vec4<f32> = vec4<f32>(0.0);
const RT_OPEN = 5000.0;
// The pixel a guided draw shades and the plane it lies in, for rays that scatter; zero in other draws.
var<private> rt_pixel: vec2<f32> = vec2<f32>(0.0);
var<private> rt_plane: vec3<f32> = vec3<f32>(0.0);
// How many times wider than a flat mirror's the view of one pixel opens after the reflection.
var<private> rt_spread: f32 = 1.0;
// Whether hits are lit by path tracing (`ray_paths.wgsl`). A pipeline is made for one or the other: the code of both in
// one shader cost the plain reflections 0.8 ms at 4K without ever running.
override PATHS: bool = false;
fn rt_paths() -> bool { return PATHS; }
// The parts of `RayParts` in `rt_control.scene.w` (`Scene::write_switches`), which the console switches.
const RT_CARS = 16u;
const RT_ROAD = 32u;
const RT_SIGNS = 64u;
fn rt_part(part: u32) -> bool { return (rt_control.scene.w & part) != 0u; }
struct RtHit { radiance: vec3<f32>, position: vec3<f32>, distance: f32, found: bool, passive_body: bool, card: vec3<f32> };
fn rt_card(triangle:vec4<u32>,hit:RayIntersection,range:f32)->vec3<f32> {
    let bary=vec3(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let tex=rt_tex(triangle,bary,log2(max(hit.t*0.004*rt_spread,0.0001)));
    let colour=unpack4x8unorm(rt_vertices[triangle.x].colour)*bary.x+unpack4x8unorm(rt_vertices[triangle.y].colour)*bary.y
        +unpack4x8unorm(rt_vertices[triangle.z].colour)*bary.z;
    return rt_own_light(2.0*tex.rgb*colour.rgb*saturate(2.0*tex.a*colour.a))*(1.0-smoothstep(range*0.65,range,hit.t));
}
fn rt_family(triangle:vec4<u32>)->u32 { return ((triangle.w>>16u)&255u)|((triangle.w>>26u)<<8u); }
// Whether the side of the triangle a ray meets is drawn, with a material that is in use.
fn rt_candidate_shows(candidate:RayIntersection,triangle:vec4<u32>,ray:vec3<f32>)->bool {
    if (triangle.w&(1u<<25u))!=0u {
        // Match raster sidedness in object space. A mirrored transform cancels
        // raster winding reversal; only the explicit baked-winding flag remains.
        let a=rt_vertices[triangle.x].position;
        let b=rt_vertices[triangle.y].position;
        let c=rt_vertices[triangle.z].position;
        let local_ray=candidate.world_to_object*vec4(ray,0.0);
        let front=dot(cross(b-a,c-a),local_ray)<0.0;
        if front==((rt_instance[candidate.instance_index].x&1u)!=0u) { return false; }
    }
    let family=rt_family(triangle);
    return family<RT_GLOSSY || rt_materials[family-RT_GLOSSY].live.x>=0.5;
}
fn trace_environment(world:vec3<f32>,normal:vec3<f32>,ray:vec3<f32>,bias:f32,range:f32)->RtHit {
    if rt_paths() { return trace_paths(world,normal,ray,bias,range); }
    let origin=world+normal*bias;
    var query:ray_query;
    // Force no-opaque (2): every candidate, including the opaque geometry, takes the sidedness,
    // live-material and alpha tests below.
    rayQueryInitialize(&query,rt_scene,RayDesc(2u,1u,0.025,range,origin,ray));
    // Glowing artwork in front of the hit: it adds its light and lets the ray through. The nearest one counts.
    var card=vec4(0.0,0.0,0.0,range);
    while rayQueryProceed(&query) {
        let candidate=rayQueryGetCandidateIntersection(&query);
        let triangle=rt_triangles[rt_triangle_index(candidate.instance_custom_data,candidate.instance_index,candidate.geometry_index,candidate.primitive_index)];
        if !rt_candidate_shows(candidate,triangle,ray) { continue; }
        let family=rt_family(triangle);
        if (triangle.w&(1u<<24u))!=0u && rt_vertices[triangle.x].surface>>28u>=6u {
            if family<RT_GLOSSY {
                if rt_part(RT_SIGNS) && candidate.t<card.w { card=vec4(rt_card(triangle,candidate,range),candidate.t); }
            } else if rt_part(RT_CARS) && rt_vertices[triangle.x].surface>>28u==6u && rt_materials[family-RT_GLOSSY].surface.w==6.0 {
                rayQueryConfirmIntersection(&query);
            }
            continue;
        }
        let bary=vec3(1.0-candidate.barycentrics.x-candidate.barycentrics.y,candidate.barycentrics);
        if (triangle.w&(1u<<24u))!=0u && rt_tex(triangle,bary,0.0).a<0.5 { continue; }
        rayQueryConfirmIntersection(&query);
    }
    let hit=rayQueryGetCommittedIntersection(&query);
    if hit.kind!=0u && hit.t<card.w { card=vec4(0.0,0.0,0.0,hit.t); }
    if hit.kind==0u { return RtHit(vec3(0.0),world,select(RT_OPEN,card.w,any(card.rgb>vec3(0.1))),false,false,card.rgb); }
    let position=origin+ray*hit.t;
    // An exact current-frame raster hit already contains its complete material and lighting.
    // Resolve it before texture/normal/shadow work that would be overwritten by screen reuse.
    let screen=rt_screen_radiance(position);
    if screen.w>=1.0 { return RtHit(screen.rgb,position,hit.t,true,false,card.rgb); }
    let triangle=rt_triangles[rt_triangle_index(hit.instance_custom_data,hit.instance_index,hit.geometry_index,hit.primitive_index)];
    let bary=vec3(1.0-hit.barycentrics.x-hit.barycentrics.y,hit.barycentrics);
    let a=rt_vertices[triangle.x]; let b=rt_vertices[triangle.y]; let c=rt_vertices[triangle.z];
    let colour=unpack4x8unorm(a.colour)*bary.x+unpack4x8unorm(b.colour)*bary.y+unpack4x8unorm(c.colour)*bary.z;
    var local_n=rt_normal(a.normal)*bary.x+rt_normal(b.normal)*bary.y+rt_normal(c.normal)*bary.z;
    let lod=log2(max(hit.t*0.004*rt_spread,0.0001));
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
    let n=normalize(transpose(mat3x3(hit.world_to_object[0],hit.world_to_object[1],hit.world_to_object[2]))*local_n);
    let tex=rt_tex(triangle,bary,lod);
    let family=rt_family(triangle);
    let kind=select(family,0u,family==RT_GLASS);
    var radiance=2.0*tex.rgb*colour.rgb;
    if kind!=0u && kind<4u {
        let ambient=select(vec3(0.35),globals.surface_ambient.rgb*globals.fog_color.w,globals.surface_ambient.w>0.5);
        let diffuse=select(vec3(0.65),globals.surface_diffuse.rgb,globals.surface_ambient.w>0.5);
        let visible=capture_sun_visibility(position,n);
        radiance=2.0*tex.rgb*(ambient*colour.rgb+diffuse*max(dot(n,-globals.light_dir.xyz),0.0)*visible);
    }
    if kind<4u { radiance=rt_hit_lit(radiance,tex.rgb,position,n); }
    if kind==3u {
        let power=bitcast<f32>(rt_instance[hit.instance_index].y);
        let distance=length(position-globals.camera_pos.xyz);
        let transmission=1.0-saturate((distance-globals.fog_range.x)/max(globals.fog_range.y-globals.fog_range.x,0.001));
        radiance+=rt_own_light(tex.rgb*tex.a*power*transmission);
    }
    if family==RT_GLASS { radiance+=rt_own_light(rt_window(a,b,c,bary,hit.object_to_world,tex)); }
    var passive=false;
    if kind>=RT_GLOSSY {
        let body=rt_materials[kind-RT_GLOSSY];
        radiance=rt_glossy_hit(body,tex.rgb,colour,n,-ray,position);
        passive=body.surface.w<11.5;
        if !passive && body.surface.w<14.5 && rt_part(RT_CARS) {
            let night=saturate(shadow_data.local_options.w);
            radiance=rt_encoded(rt_linear(radiance)+rt_linear(rt_own_light(rt_encoded(rt_car_lamp(u32(body.surface.w+0.1),tex.rgb,night)))));
        }
    }
    return RtHit(mix(radiance,screen.rgb,screen.w),position,hit.t,true,passive,card.rgb);
}
