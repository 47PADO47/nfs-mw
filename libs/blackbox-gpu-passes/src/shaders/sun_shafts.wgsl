// Sunlight scattered by the air, marched through the sun's shadow maps at half resolution.
struct Globals { view_proj: mat4x4<f32>, camera_pos: vec4<f32>, light_dir: vec4<f32>, fog_color: vec4<f32>, fog_range: vec4<f32>, rayleigh: vec4<f32>, mie: vec4<f32>, to_sun: vec4<f32>, surface_ambient: vec4<f32>, surface_diffuse: vec4<f32> };
// previous: the view projection of the frame before. tuning: strength, share of the sun the clouds let through, mist in
// the air (0 to 1), and how much of the air of the frame before stays (0 to 1).
struct Params { inverse: mat4x4<f32>, previous: mat4x4<f32>, tuning: vec4<f32> };
// The leading part of the shadow receiver's block (`shadow_receiver.wgsl`).
struct ShadowData {
    matrices: array<mat4x4<f32>,4>, splits: vec4<f32>, options: vec4<f32>,
    camera: vec4<f32>, forward: vec4<f32>, sun: vec4<f32>, texels: vec4<f32>,
    depth_spans: vec4<f32>, softness: vec4<f32>, contact: vec4<f32>, ambient: vec4<f32>,
    environment: vec4<f32>, world: vec4<f32>, debug: vec4<f32>, projected: vec4<f32>,
    resolutions: vec4<f32>, cloud: vec4<f32>,
};
@group(0) @binding(0) var<uniform> globals: Globals;
@group(1) @binding(0) var depth: texture_depth_2d;
@group(1) @binding(1) var<uniform> params: Params;
@group(1) @binding(2) var<uniform> shadows: ShadowData;
@group(1) @binding(3) var cascades: texture_depth_2d_array;
@group(1) @binding(4) var detail: texture_depth_2d_array;
@group(1) @binding(5) var cloud: texture_2d<f32>;
@group(1) @binding(6) var shadow_sampler: sampler_comparison;
// The half-resolution image a pass reads. The march leaves the ray's lit share (r) and shaded share (b), times its
// strength, with the scene distance it went to (g). The last pass turns them into light to add and the share of the scene
// to take away.
@group(2) @binding(0) var image: texture_2d<f32>;
// Smoothed air of the frame before. Alpha carries the wide shade estimate, independent of the local ray.
@group(2) @binding(1) var before: texture_2d<f32>;

// Furthest air that shows shafts, in metres.
const REACH = 400.0;
const STEPS = 28;
// Metres of air that bring the light to 63% of its ceiling, in clear weather.
const CLEAR_LENGTH = 35.0;
// The brightest a shaft gets in clear air amid full shade, looking straight at the sun.
const GAIN = 4.0;
// The most of the scene that shaded air takes away, looking straight at the sun. The sky and the fog are drawn as if all
// air were lit, so shade between them and the eye has to remove light for a shaft to stand out.
const SHADE = 0.35;
// The order in which the sixteen pixels of a 4x4 block share out one step.
const ORDER = array<f32,16>(0.0,8.0,2.0,10.0, 12.0,4.0,14.0,6.0, 3.0,11.0,1.0,9.0, 15.0,7.0,13.0,5.0);

@vertex fn vs_main(@builtin(vertex_index) i:u32)->@builtin(position) vec4<f32> {
    let p=array<vec2<f32>,3>(vec2(-1.0,-1.0),vec2(3.0,-1.0),vec2(-1.0,3.0));
    return vec4(p[i],0.0,1.0);
}
fn world_at(uv:vec2<f32>,z:f32)->vec3<f32> {
    let h=params.inverse*vec4(uv*vec2(2.0,-2.0)+vec2(-1.0,1.0),max(z,0.000001),1.0);
    return h.xyz/h.w;
}
// How far the shadow maps reach, or 0 without them: air whose shade is unknown stays dark.
fn reach()->f32 {
    let count=u32(shadows.camera.w);
    if shadows.options.x<0.5 || shadows.projected.x>0.5 || count==0u { return 0.0; }
    return min(shadows.splits[count-1u],REACH);
}
fn scene_ray(uv:vec2<f32>)->vec4<f32> {
    let size=vec2<f32>(textureDimensions(depth));
    let z=textureLoad(depth,vec2<i32>(clamp(uv,vec2(0.0),vec2(0.999999))*size),0);
    let ray=world_at(uv,z)-globals.camera_pos.xyz;
    let distance=length(ray);
    return vec4(ray/max(distance,0.0001),min(distance,REACH));
}

fn cloud_texel(p:vec2<i32>)->f32 {
    return textureLoad(cloud,clamp(p,vec2(0),vec2<i32>(textureDimensions(cloud))-1),0).r;
}
fn cloud_light(p:vec3<f32>,sun:vec3<f32>)->f32 {
    if shadows.cloud.w<0.5 || sun.z<=0.05 { return 1.0; }
    let uv=(p.xy-p.z*sun.xy/sun.z-shadows.cloud.xy)/8000.0+0.5;
    let edge=min(uv,1.0-uv);
    if min(edge.x,edge.y)<=0.0 { return 1.0; }
    let at=uv*vec2<f32>(textureDimensions(cloud))-0.5;
    let base=vec2<i32>(floor(at));
    let f=fract(at);
    let light=mix(mix(cloud_texel(base),cloud_texel(base+vec2(1,0)),f.x),
        mix(cloud_texel(base+vec2(0,1)),cloud_texel(base+vec2(1,1)),f.x),f.y);
    return mix(1.0,light,smoothstep(0.0,0.04,min(edge.x,edge.y))*smoothstep(0.05,0.15,sun.z));
}
// Sunlight at a point in the air, or -1 where no shadow map covers it.
fn sun_reaches(p:vec3<f32>)->f32 {
    let along=dot(p-shadows.camera.xyz,shadows.forward.xyz);
    for(var i=0u;i<u32(shadows.camera.w);i++) {
        if along>shadows.splits[i] { continue; }
        let h=shadows.matrices[i]*vec4(p,1.0);
        let q=h.xyz/h.w;
        let uv=q.xy*vec2(0.5,-0.5)+0.5;
        if any(uv<vec2(0.0)) || any(uv>=vec2(1.0)) || q.z<0.0 || q.z>1.0 { continue; }
        let split_maps=shadows.softness.w>0.5;
        if split_maps && i<2u { return textureSampleCompareLevel(detail,shadow_sampler,uv,i32(i),q.z-0.00003); }
        return textureSampleCompareLevel(cascades,shadow_sampler,uv,i32(i)-select(0,2,split_maps),q.z-0.00003);
    }
    return -1.0;
}

// Light scattered towards the eye: 1 looking into the sun, about a fifth looking across or away from it.
fn phase(cosine:f32)->f32 {
    let g=0.6;
    let forward=(1.0-g*g)/pow(max(1.0+g*g-2.0*g*cosine,0.01),1.5);
    return 0.12+0.09*forward;
}

fn half_size()->vec2<f32> { return vec2<f32>((textureDimensions(depth)+vec2(1u))/2u); }

@fragment fn fs_march(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    let ray=scene_ray(pixel.xy/half_size());
    let limit=reach();
    let sun=-globals.light_dir.xyz;
    let risen=smoothstep(0.0,0.06,sun.z);
    if limit<=0.0 || risen<=0.0 { return vec4(0.0,ray.w,0.0,1.0); }
    let end=min(ray.w,limit);
    let block=vec2<u32>(pixel.xy)%4u;
    let offset=(ORDER[block.y*4u+block.x]+0.5)/16.0;
    var lit=0.0;
    var full=0.0;
    var clouds=1.0;
    for(var i=0;i<STEPS;i++) {
        // Steps lengthen with distance: shafts close by need the finer ones.
        let s=(f32(i)+offset)/f32(STEPS);
        let t=end*s*sqrt(s);
        let step=end*1.5*sqrt(s)/f32(STEPS);
        let p=globals.camera_pos.xyz+ray.xyz*t;
        if i%7==0 { clouds=cloud_light(p,sun); }
        // The haze lies near the ground.
        let air=exp(-max(p.z-globals.camera_pos.z,0.0)/90.0)*(1.0-smoothstep(0.5*limit,limit,t));
        let light=sun_reaches(p);
        if light<0.0 { continue; }
        lit+=light*clouds*air*step;
        full+=air*step;
    }
    // A high sun shines down through little air, a low one along the ground.
    let low=1.0-smoothstep(0.35,0.85,sun.z);
    let fog=clamp((limit-globals.fog_range.x)/max(globals.fog_range.y-globals.fog_range.x,1.0),0.0,1.0);
    let thickness=1.0+0.6*low+params.tuning.z+fog;
    let haze=1.0-exp(-full*thickness/CLEAR_LENGTH);
    let share=lit/max(full,0.001);
    let strength=phase(dot(ray.xyz,sun))*haze*mix(0.12,1.0,low)*risen*params.tuning.y;
    return vec4(strength*share,ray.w,strength*(1.0-share),1.0);
}

fn same_surface(a:f32,b:f32)->f32 { return exp(-abs(a-b)/(0.3+0.06*min(a,b))); }

// Contrast comes from the shade around the ray. A single fixed set of taps repeats the
// outlines of branches and buildings inside the beams. Rotate the disk between pixels of
// the march pattern so the tent below combines sixteen different sets of directions.
fn surrounding_shade(at:vec2<i32>,last:vec2<i32>)->f32 {
    let spread=f32(last.y)/5.0;
    let block=at%vec2(4);
    let rotation=ORDER[block.y*4+block.x]*(6.2831853/16.0);
    var sum=vec2(0.0001);
    for(var i=0;i<16;i++) {
        let angle=f32(i)*2.39996+rotation;
        let place=vec2(cos(angle),sin(angle))*sqrt((f32(i)+0.5)/16.0)*spread;
        sum+=textureLoad(image,clamp(at+vec2<i32>(round(place)),vec2(0),last),0).rb;
    }
    return sum.y/(sum.x+sum.y);
}

// The air of the frame before in direction `ray`, and how far it can be trusted. Shafts hang from the sun, so they keep
// their direction while the camera moves; only its rotation counts.
fn air_before(ray:vec3<f32>,distance:f32)->vec4<f32> {
    let clip=params.previous*vec4(ray,0.0);
    if params.tuning.w<=0.0 || clip.w<=0.0 { return vec4(0.0); }
    let uv=clip.xy/clip.w*vec2(0.5,-0.5)+0.5;
    if any(uv<vec2(0.0)) || any(uv>vec2(1.0)) { return vec4(0.0); }
    let last=vec2<i32>(textureDimensions(before))-1;
    let place=uv*half_size()-0.5;
    let base=vec2<i32>(floor(place));
    let f=fract(place);
    var sum=vec3(0.0);
    var weight=0.0;
    for(var y=0;y<2;y++) { for(var x=0;x<2;x++) {
        let there=textureLoad(before,clamp(base+vec2(x,y),vec2(0),last),0);
        // Looser than the box: grass and leaves change their distance all the time.
        let same=exp(-abs(there.g-distance)/(2.0+0.3*min(there.g,distance)));
        let w=select(1.0-f.x,f.x,x==1)*select(1.0-f.y,f.y,y==1)*same;
        sum+=there.rba*w; weight+=w;
    }}
    return vec4(sum/max(weight,0.0001),weight);
}

// A box that holds every step offset of the 4x4 block equally often, wherever it lies: the offsets cancel out.
@fragment fn fs_smooth(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    let at=vec2<i32>(pixel.xy);
    let last=vec2<i32>(textureDimensions(image))-1;
    let here=textureLoad(image,at,0);
    var sum=vec2(0.0);
    var weight=0.0;
    for(var y=-2;y<=2;y++) { for(var x=-2;x<=2;x++) {
        let there=textureLoad(image,clamp(at+vec2(x,y),vec2(0),last),0);
        let w=select(1.0,0.5,abs(x)==2)*select(1.0,0.5,abs(y)==2)*same_surface(there.g,here.g);
        sum+=there.rb*w; weight+=w;
    }}
    let mean=sum/weight;
    let old=air_before(scene_ray(pixel.xy/half_size()).xyz,here.g);
    let air=mix(vec3(mean,surrounding_shade(at,last)),old.xyz,params.tuning.w*old.w);
    return vec4(air.x,here.g,air.y,air.z);
}

// Two four-wide boxes give a tent with equal weight for each rotation. Filter only
// the wide shade estimate. The local light and shade keep their depth edges.
fn filtered_shade(at:vec2<i32>)->f32 {
    let last=vec2<i32>(textureDimensions(image))-1;
    var shade=0.0;
    for(var y=-3;y<=3;y++) { for(var x=-3;x<=3;x++) {
        let w=f32((4-abs(x))*(4-abs(y)));
        shade+=textureLoad(image,clamp(at+vec2(x,y),vec2(0),last),0).a*w;
    }}
    return shade/256.0;
}

@fragment fn fs_light(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    let at=vec2<i32>(pixel.xy);
    let air=textureLoad(image,at,0);
    // The sky and the fog over a far surface hold the light of a fully lit ray already.
    let held=smoothstep(60.0,300.0,air.g)*air.r/max(air.r+air.b,0.0001);
    let added=GAIN*(1.0+0.5*params.tuning.z)*air.r*(1.0-held)
        *pow(filtered_shade(at),2.0);
    return vec4(added,air.g,SHADE*air.b,1.0);
}

// Light to add, and the share of the scene to keep.
fn composite(pixel:vec4<f32>)->vec4<f32> {
    let uv=pixel.xy/vec2<f32>(textureDimensions(depth));
    let distance=scene_ray(uv).w;
    let size=vec2<i32>(textureDimensions(image));
    let at=pixel.xy*0.5-0.5;
    let base=vec2<i32>(floor(at));
    let f=fract(at);
    var sum=vec2(0.0);
    var weight=0.0;
    for(var y=0;y<2;y++) { for(var x=0;x<2;x++) {
        let there=textureLoad(image,clamp(base+vec2(x,y),vec2(0),size-1),0);
        let w=select(1.0-f.x,f.x,x==1)*select(1.0-f.y,f.y,y==1)*max(same_surface(there.g,distance),0.0001);
        sum+=there.rb*w; weight+=w;
    }}
    let shafts=min(params.tuning.x*sum/max(weight,0.000001),vec2(0.9,0.8));
    let light=mix(vec3(1.0),globals.surface_diffuse.rgb,globals.surface_ambient.w);
    return vec4(shafts.x*light,1.0-shafts.y);
}
@fragment fn fs_composite(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> { return composite(pixel); }
@fragment fn fs_composite_srgb(@builtin(position) pixel:vec4<f32>)->@location(0) vec4<f32> {
    let c=composite(pixel);
    return vec4(select(pow((c.rgb+0.055)/1.055,vec3(2.4)),c.rgb/12.92,c.rgb<=vec3(0.04045)),c.a);
}
