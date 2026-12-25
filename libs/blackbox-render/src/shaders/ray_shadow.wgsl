enable wgpu_ray_query, wgpu_binding_array;
// Central or finite-disc sun visibility. Samples are world-anchored; the opt-in frame cycle varies them.
// `cycle`: frames that share one sample set, this frame's turn, screen-space sample noise (1) or white noise per pixel
// and frame (2), rays of a small surface or the frame number of the white noise.
// `colour`: RGBA8. `normal`: octahedral. `surface`: 1 + normal map layer (0: none), shadow mode in the top four bits.
struct RtVertex { position: vec3<f32>, colour: u32, uv: vec2<f32>, normal: u32, surface: u32 };
@group(0) @binding(1) var rt_scene: acceleration_structure;
@group(0) @binding(2) var<storage,read> rt_vertices: array<RtVertex>;
@group(0) @binding(3) var<storage,read> rt_triangles: array<vec4<u32>>;
@group(0) @binding(4) var rt_textures: texture_2d_array<f32>;
@group(0) @binding(5) var rt_sampler: sampler;
struct RtControl { scene: vec4<u32>, tuning: vec4<f32> };
@group(2) @binding(1) var<uniform> rt_control: RtControl;
// The textures near the camera, read at full detail; `rt_control.scene.z` is the finest side in pixels a ray may read.
@group(0) @binding(0) var rt_detail_textures: binding_array<texture_2d<f32>>;
struct Params { inverse: mat4x4<f32>, view_proj: mat4x4<f32>, camera: vec4<f32>, sun: vec4<f32>, screen: vec4<f32>, tuning: vec4<f32>, soft: vec4<f32>, cycle: vec4<f32> };
@group(1) @binding(0) var<uniform> params: Params;
@group(1) @binding(1) var depth: texture_depth_2d;
@group(1) @binding(2) var normals: texture_2d<f32>;
// The half-resolution scout pass, read by `fs_refine` only.
@group(1) @binding(3) var scout: texture_2d<f32>;
@group(1) @binding(4) var scout_surfaces: texture_2d<u32>;
fn unproject(uv: vec2<f32>, d: f32) -> vec3<f32> {
    let p = params.inverse * vec4(uv.x*2.0-1.0,1.0-uv.y*2.0,d,1.0);
    return p.xyz/p.w;
}
fn alpha(layer:u32,uv:vec2<f32>)->f32 {
    if (layer&32768u)!=0u {
        let slot=layer&32767u; let size=textureDimensions(rt_detail_textures[slot]);
        let level=log2(f32(max(size.x,size.y))/f32(rt_control.scene.z));
        return textureSampleLevel(rt_detail_textures[slot],rt_sampler,uv,max(level,0.0)).a;
    }
    return textureSampleLevel(rt_textures,rt_sampler,uv,i32(layer),0.0).a;
}
@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    let p=vec2(f32((i<<1u)&2u),f32(i&2u)); return vec4(p*2.0-1.0,0.0,1.0);
}
// `flags` 4 (terminate on first hit) suits callers that drop the occluder distance (`.y`): any confirmed
// candidate is an occluder, so visibility is the same, only `.y` is no longer the nearest one.
fn sun_visibility_ray(origin:vec3<f32>,ray:vec3<f32>,bias:f32,flags:u32)->vec2<f32> {
    var query:ray_query;
    rayQueryInitialize(&query,rt_scene,RayDesc(flags,2u,bias*0.5,params.sun.w,origin,ray));
    while rayQueryProceed(&query) {
        // Opaque-blend triangles sit in an OPAQUE geometry and commit without reaching here, so every
        // candidate is a cutout from geometry 0, which starts at the instance's first triangle.
        let candidate=rayQueryGetCandidateIntersection(&query);
        let t=rt_triangles[candidate.instance_custom_data+candidate.primitive_index];
        let a=rt_vertices[t.x]; let b=rt_vertices[t.y]; let c=rt_vertices[t.z];
        let mode=a.surface>>28u;
        if mode!=0u && !(mode==4u && params.tuning.y>0.5) {
            let bary=vec3(1.0-candidate.barycentrics.x-candidate.barycentrics.y,candidate.barycentrics);
            let uv=a.uv*bary.x+b.uv*bary.y+c.uv*bary.z;
            // Original tree/window cutouts use only texture alpha. Avoid a second
            // texture sample and skip reading three vertex colours in that case.
            var opacity=alpha(t.w&65535u,uv);
            if !(mode==2u && params.tuning.y>0.5) {
                opacity*=dot(vec3(f32(a.colour>>24u),f32(b.colour>>24u),f32(c.colour>>24u))/255.0,bary);
            }
            if mode==3u && params.tuning.y>0.5 { opacity*=2.0; }
            let world_cutout = mode==5u || mode==3u;
            if select(opacity<0.5,opacity<=0.375,world_cutout) { continue; }
        }
        // Shadow maps also draw casters without back-face culling.
        rayQueryConfirmIntersection(&query);
    }
    let hit=rayQueryGetCommittedIntersection(&query);
    return vec2(select(1.0,0.0,hit.kind!=0u),select(0.0,hit.t,hit.kind!=0u));
}
fn sun_random(p:vec2<u32>,i:u32)->f32 {
    var h=p.x*1664525u+p.y*1013904223u+i*2246822519u;
    h=(h^(h>>16u))*2246822519u;h=h^(h>>13u);
    return f32(h&16777215u)/16777216.0;
}
fn gradient_noise(p:vec2<f32>)->f32 { return fract(52.9829189*fract(dot(p,vec2(0.06711056,0.00583715)))); }
fn nonzero_sign(v:vec2<f32>)->vec2<f32> { return select(vec2(-1.0),vec2(1.0),v>=vec2(0.0)); }
fn encode_normal(n:vec3<f32>)->vec2<f32> {
    let v=n/(abs(n.x)+abs(n.y)+abs(n.z));
    return select((1.0-abs(v.yx))*nonzero_sign(v.xy),v.xy,v.z>=0.0);
}
fn decode_normal(e:vec2<f32>)->vec3<f32> {
    let z=1.0-abs(e.x)-abs(e.y);
    return normalize(vec3(select(e,(1.0-abs(e.yx))*nonzero_sign(e),z<0.0),z));
}
// The filter's surface test per ray cell: camera-relative position and octahedral normal of the cell's
// representative receiver, bit-exact, so the filter needs no depth/normal loads or reprojection per tap.
// 0x80008000 never comes out of pack2x16snorm and marks a cell without a surface.
fn surface_cell(world:vec3<f32>,n:vec3<f32>,valid:bool)->vec4<u32> {
    if !valid { return vec4(0u,0u,0u,0x80008000u); }
    return vec4(bitcast<vec3<u32>>(world-params.camera.xyz),pack2x16snorm(encode_normal(n)));
}
// The smaller of the two one-sided depth steps along `axis`, so a step off the surface never bends its plane.
fn depth_step(c:vec2<i32>,axis:vec2<i32>,d:f32)->f32 {
    let high=vec2<i32>(params.screen.xy)-vec2(1);
    let after=textureLoad(depth,min(c+axis,high),0)-d;
    let before=d-textureLoad(depth,max(c-axis,vec2(0)),0);
    return select(before,after,abs(after)<abs(before));
}
// The geometric normal of the triangle under pixel `c`. Reversed infinite depth is affine across a plane's image,
// so its slope gives the plane in clip space, and the transposed view-projection takes that to the world without
// subtracting nearly equal positions. A surface a pixel wide has no slope of its own and keeps its shading normal.
fn plane_normal(c:vec2<i32>,d:f32,n:vec3<f32>)->vec3<f32> {
    let step=vec2(depth_step(c,vec2(1,0),d),depth_step(c,vec2(0,1),d));
    if max(abs(step.x),abs(step.y))>d*0.05 { return n; }
    let slope=step*params.screen.xy*vec2(0.5,-0.5);
    let ndc=(vec2<f32>(c)+0.5)/params.screen.xy*vec2(2.0,-2.0)+vec2(-1.0,1.0);
    let plane=(vec4(slope,-1.0,d-dot(slope,ndc))*params.view_proj).xyz;
    return select(n,plane/max(length(plane),1e-20),dot(plane,plane)>1e-30);
}
struct Receiver { world:vec3<f32>, normal:vec3<f32>, origin:vec3<f32>, weight:f32, surface:bool };
// `weight` is 0 where no ray may be cast. Missing or incomplete scenes must retain cascades, never imply
// unoccluded sunlight.
fn receiver(c:vec2<i32>)->Receiver {
    let d=textureLoad(depth,c,0);
    let encoded=textureLoad(normals,c,0);
    var r:Receiver;
    r.world=unproject((vec2<f32>(c)+0.5)/params.screen.xy,max(d,1e-8));
    r.normal=normalize(encoded.xyz*2.0-1.0);
    r.surface=d>0.0 && encoded.a>=0.5;
    if !r.surface || rt_control.scene.y==0u { return r; }
    r.weight=1.0-smoothstep(params.camera.w*0.8,params.camera.w,distance(r.world,params.camera.xyz));
    if r.weight<=0.0 { return r; }
    // Face the geometric plane toward the light for thin, two-sided foliage.
    let plane=plane_normal(c,d,r.normal);
    r.origin=r.world+select(-plane,plane,dot(plane,params.sun.xyz)>=0.0)*params.tuning.x;
    return r;
}
// Visibility, coverage and mean blocker distance of `count` rays over the sun disc, or one central ray. `cell`
// seeds the screen-space noise.
fn sun_rays(r:Receiver,cell:vec2<f32>,count:u32,flags:u32)->vec4<f32> {
    let bias=params.tuning.x;
    if params.soft.x<=0.0 {
        let sample=sun_visibility_ray(r.origin,params.sun.xyz,bias,flags);
        return vec4(sample.x,r.weight,sample.y,1.0);
    }
    // Rotate +Z to the sun. The basis stays continuous throughout the daylight hemisphere,
    // unlike choosing a different cross-product axis at an angular threshold.
    let denominator=max(1.0+params.sun.z,0.000001);
    let tangent=normalize(vec3(1.0-params.sun.x*params.sun.x/denominator,
        -params.sun.x*params.sun.y/denominator,-params.sun.x));
    let bitangent=cross(params.sun.xyz,tangent);
    // One lattice of `strata` directions, evenly spread in angle and area and shifted per receiver. The frames of a
    // cycle trace it in turns, so whatever averages them (history, the upscaler) sees all of it.
    let frames=u32(params.cycle.x);
    let turn=u32(params.cycle.y);
    let strata=count*frames;
    let lattice=bitcast<vec3<u32>>(vec3<i32>(floor(r.world*32.0)));
    let seed=vec2(lattice.x^(lattice.z*2246822519u),lattice.y^(lattice.z*3266489917u));
    var shift=vec2(sun_random(seed,0u),sun_random(seed,1u));
    if params.cycle.z>1.5 {
        let frame=u32(params.cycle.w)*2u;
        shift=vec2(sun_random(vec2<u32>(cell),frame),sun_random(vec2<u32>(cell),frame+1u));
    } else if params.cycle.z>0.5 { shift=vec2(gradient_noise(cell),gradient_noise(cell+vec2(47.0,17.0))); }
    var visible=0.0; var separation=0.0; var hits=0.0;
    for(var i=0u;i<count;i++) {
        // Neighbouring steps of the golden ratio spread best, so a frame takes a run of radii at even angles.
        let radius=sqrt(fract(shift.x+f32(turn*count+i)*0.61803399))*params.soft.x;
        let angle=6.28318531*(f32(i*frames+turn)+shift.y)/f32(strata);
        let ray=normalize(params.sun.xyz+radius*(cos(angle)*tangent+sin(angle)*bitangent));
        let sample=sun_visibility_ray(r.origin,ray,bias,flags);
        visible+=sample.x;
        if sample.x<0.5 { separation+=sample.y; hits+=1.0; }
    }
    return vec4(visible/f32(count),r.weight,separation/max(hits,1.0),1.0);
}
const UNCOVERED=vec4<f32>(1.0,0.0,0.0,1.0);
fn centre(pixel:vec2<f32>,size:vec2<f32>)->vec2<i32> {
    return min(vec2<i32>(pixel/size*params.screen.xy),vec2<i32>(params.screen.xy)-vec2(1));
}
@fragment fn fs_main(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    // The unfiltered mask is Rg8: it keeps visibility and coverage, never the occluder distance.
    let r=receiver(centre(pixel.xy,params.tuning.zw));
    if r.weight<=0.0 { return UNCOVERED; }
    return sun_rays(r,pixel.xy,u32(params.soft.y),4u);
}
struct Filtered { @location(0) visibility:vec4<f32>, @location(1) surface:vec4<u32> };
// The filter sizes penumbrae from the nearest occluder distance, so these rays need the closest hit.
fn filtered(pixel:vec2<f32>,size:vec2<f32>,count:u32)->Filtered {
    let r=receiver(centre(pixel,size));
    let surface=surface_cell(r.world,r.normal,r.surface);
    if r.weight<=0.0 { return Filtered(UNCOVERED,surface); }
    return Filtered(sun_rays(r,pixel,count,0u),surface);
}
@fragment fn fs_filtered(@builtin(position) pixel:vec4<f32>)->Filtered {
    return filtered(pixel.xy,params.tuning.zw,u32(params.soft.y));
}
// Nine cells decide together, so a cell needs few rays.
const SCOUT_RAYS=2u;
@fragment fn fs_scout(@builtin(position) pixel:vec4<f32>)->Filtered {
    return filtered(pixel.xy,ceil(params.screen.xy*0.5),SCOUT_RAYS);
}
// Full resolution: the scout cells around a pixel settle it where they agree on full light or full shade, and only
// the edges between them take the full ray count. Surfaces the scout has too few cells of (foliage, wires) trace a
// few rays of their own. These rays stop at the first occluder: its distance only sizes the filter, and the pixels
// around it are full resolution already.
@fragment fn fs_refine(@builtin(position) pixel:vec4<f32>)->Filtered {
    let p=vec2<i32>(pixel.xy);
    let r=receiver(p);
    let surface=surface_cell(r.world,r.normal,r.surface);
    if r.weight<=0.0 { return Filtered(UNCOVERED,surface); }
    let high=vec2<i32>(textureDimensions(scout))-vec2(1);
    let footprint=params.screen.w*distance(r.world,params.camera.xyz);
    let tolerance=clamp(footprint*0.5,0.006,0.035);
    let relative=r.world-params.camera.xyz;
    var low=1.0; var top=0.0; var separation=0.0; var found=0.0;
    for(var y=-1;y<=1;y++) { for(var x=-1;x<=1;x++) {
        let c=clamp(p/2+vec2(x,y),vec2(0),high);
        let cell=textureLoad(scout_surfaces,c,0);
        if cell.w==0x80008000u { continue; }
        if dot(r.normal,decode_normal(unpack2x16snorm(cell.w)))<0.95 { continue; }
        if abs(dot(bitcast<vec3<f32>>(cell.xyz)-relative,r.normal))>tolerance { continue; }
        let value=textureLoad(scout,c,0);
        if value.g<=0.0 { continue; }
        low=min(low,value.r); top=max(top,value.r); separation+=value.b; found+=1.0;
    } }
    let settled=found>=3.0;
    if settled && (low>=0.999 || top<=0.001) {
        return Filtered(vec4(low,r.weight,separation/found,1.0),surface);
    }
    let count=u32(select(params.cycle.w,params.soft.y,settled));
    return Filtered(sun_rays(r,pixel.xy,count,4u),surface);
}
