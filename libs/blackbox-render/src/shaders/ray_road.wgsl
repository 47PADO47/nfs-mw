// Vulkan one-bounce geometry reflections. The authored wet material still composites the result.
const RT_ROAD_REDRAW = true;
@group(1) @binding(7) var<uniform> road_control: vec4<f32>;
@group(1) @binding(8) var road_colour: texture_2d<f32>;
@group(1) @binding(9) var road_depth: texture_depth_2d;
@group(1) @binding(10) var road_environment: texture_cube<f32>;
@group(1) @binding(11) var road_sampler: sampler;
@group(1) @binding(12) var road_filtered_environment: texture_cube<f32>;
// `trace`: whether the reflection weighs enough to trace; otherwise use the stable background.
fn road_environment_at(world:vec3<f32>,normal:vec3<f32>,mirrored:vec3<f32>,pool:f32,footprint:f32,trace:bool,opaque:bool)->vec3<f32> {
    // A single ray resolves a mirror sample. Rough film keeps the broad sky response, unless its rays may scatter.
    let film=road_film_traced();
    let mirror = select(mix(1.0,smoothstep(0.0,0.85,pool),light.reflection.w),1.0,film);
    if mirror<=0.0 || !trace || road_control.x<0.5 || globals.fog_range.w>0.5 || rt_control.scene.x==0u || rt_control.tuning.x<=0.0 { return road_ray_background(mirrored); }
    let roughness=mix(0.32,0.07,pool);
    var ray=mirrored;
    if film { ray=road_scattered(world,normal,mirrored,pool,roughness); }
    let result=trace_environment(world,normal,ray,max(0.03,footprint*0.1),road_control.z);
    rt_guide=vec4(result.distance,roughness,0.0,1.0);
    if !result.found { return road_ray_background(ray)+result.card; }
    let fade=1.0-smoothstep(road_control.z*(1.0-road_control.w),road_control.z,result.distance);
    let weight=fade*rt_control.tuning.x*mirror;
    // A single scattered ray that meets a small lamp would sparkle.
    var ceiling=mix(1.0,select(4.0,mix(2.5,4.0,pool),film),shadow_data.local_options.w);
    if rt_paths() { ceiling=mix(1.0,2.5,saturate(rt_control.bounce.w)); }
    let traced=clamp(result.radiance+result.card,vec3(0.0),vec3(ceiling));
    if weight>=1.0 { return traced; }
    return mix(road_ray_background(ray),traced,weight);
}
fn road_film_traced()->bool { return !rt_paths() && rt_pixel.x>0.0 && rt_part(RT_ROAD) && textureDimensions(rt_mirror).x>1u; }
// One direction of the lobe of a wet surface: its visible microfacets (E. Heitz, "Sampling the GGX Distribution of
// Visible Normals", 2018). The road's relief is in the roughness, so the film scatters about the road's own plane.
fn road_scattered(world:vec3<f32>,normal:vec3<f32>,mirrored:vec3<f32>,pool:f32,roughness:f32)->vec3<f32> {
    let n=normalize(mix(rt_plane,normal,pool));
    let side=normalize(cross(select(vec3(0.0,0.0,1.0),vec3(1.0,0.0,0.0),abs(n.z)>0.9),n));
    let basis=mat3x3(side,cross(n,side),n);
    let alpha=roughness*roughness;
    let v=transpose(basis)*normalize(globals.camera_pos.xyz-world);
    let wide=normalize(vec3(alpha*v.xy,max(v.z,0.001)));
    let t1=normalize(select(vec3(1.0,0.0,0.0),vec3(-wide.y,wide.x,0.0),dot(wide.xy,wide.xy)>1e-8));
    let t2=cross(wide,t1);
    let u=ray_random(vec3(vec2<u32>(rt_pixel),rt_control.scene.w>>12u));
    let radius=sqrt(u.x);
    let turn=6.2831853*u.y;
    let x=radius*cos(turn);
    let lift=0.5*(1.0+wide.z);
    let y=mix(sqrt(max(1.0-x*x,0.0)),radius*sin(turn),lift);
    let h=x*t1+y*t2+sqrt(max(1.0-x*x-y*y,0.0))*wide;
    let facet=basis*normalize(vec3(alpha*h.xy,max(h.z,0.0)));
    let ray=reflect(normalize(world-globals.camera_pos.xyz),facet);
    if dot(ray,rt_plane)<=0.0 { return mirrored; }
    return ray;
}
// A 3-in 3-out integer hash of the PCG family (M. Jarzynski and M. Olano, 2020).
fn ray_random(v:vec3<u32>)->vec2<f32> {
    var p=v*1664525u+1013904223u;
    p.x+=p.y*p.z; p.y+=p.z*p.x; p.z+=p.x*p.y;
    p^=p>>vec3(16u);
    p.x+=p.y*p.z; p.y+=p.z*p.x;
    return vec2<f32>(p.xy>>vec2(8u))/16777216.0;
}

fn rt_screen_radiance(position:vec3<f32>)->vec4<f32> {
    if rt_control.tuning.y<=0.0 { return vec4(0.0); }
    // Reuse fully shaded current pixels only when they describe the exact RT hit.
    // This retains decals and material detail, without using screen depth for intersection.
    let clip=globals.view_proj*vec4(position,1.0);
    let uv=clip.xy/max(clip.w,1e-6)*vec2(0.5,-0.5)+0.5;
    if clip.w>0.0 && all(uv>vec2(0.0)) && all(uv<vec2(1.0)) {
        let size=vec2<i32>(textureDimensions(road_depth));
        let depth=textureLoad(road_depth,clamp(vec2<i32>(uv*vec2<f32>(size)),vec2(0),size-1),0);
        if depth>0.0 && abs(road_control.y/depth-clip.w)<max(0.15,clip.w*0.003) {
            return vec4(rt_own_light(textureSampleLevel(road_colour,road_sampler,uv,0.0).rgb),rt_control.tuning.y);
        }
    }
    return vec4(0.0);
}

// The wet surface dims all it mirrors by the square root of the night tint. A lamp, or a pixel that has the tint
// already, must not get it a second time. Path tracing keeps its own balance.
fn rt_own_light(c:vec3<f32>)->vec3<f32> {
    if rt_paths() { return c; }
    return c/sqrt(mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w));
}

fn rt_hit_environment(position:vec3<f32>,direction:vec3<f32>,roughness:f32)->vec3<f32> {
    return road_probe_at(position,direction,roughness);
}

// At night a hit is lit as the raster lights it: the tint over the sky, then the lamps around it. Without this a dark
// building that no pixel shows is brighter in a puddle than it is itself. Path tracing lights its hits itself.
fn rt_hit_lit(lit:vec3<f32>,albedo:vec3<f32>,position:vec3<f32>,n:vec3<f32>)->vec3<f32> {
    let level=shadow_data.local_options.w;
    if level<=0.0 { return lit; }
    return rt_own_light(lit*mix(vec3(1.0),vec3(0.30,0.35,0.45),level)+albedo*local_lighting(position,n));
}
fn rt_body_lit(lit:vec3<f32>,albedo:vec3<f32>,position:vec3<f32>,n:vec3<f32>,sun:f32)->vec3<f32> {
    if !rt_paths() { return lit; }
    let night=mix(vec3<f32>(1.0),vec3<f32>(0.30,0.35,0.45),saturate(rt_control.bounce.w));
    return lit*night+albedo*rt_local_lighting(position+n*0.015,n);
}
