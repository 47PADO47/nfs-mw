// Vulkan one-bounce geometry reflections. The authored wet material still composites the result.
const RT_ROAD_REDRAW = true;
@group(1) @binding(7) var<uniform> road_control: vec4<f32>;
@group(1) @binding(8) var road_colour: texture_2d<f32>;
@group(1) @binding(9) var road_depth: texture_depth_2d;
@group(1) @binding(10) var road_environment: texture_cube<f32>;
@group(1) @binding(11) var road_sampler: sampler;
@group(1) @binding(12) var road_filtered_environment: texture_cube<f32>;
// `trace`: whether the reflection weighs enough to trace; otherwise use the stable background.
fn road_environment_at(world:vec3<f32>,normal:vec3<f32>,ray:vec3<f32>,pool:f32,footprint:f32,trace:bool,opaque:bool)->vec3<f32> {
    // A single ray resolves a mirror sample. Rough film keeps the broad sky response.
    let mirror = mix(1.0,smoothstep(0.0,0.85,pool),light.reflection.w);
    if mirror<=0.0 || !trace || road_control.x<0.5 || globals.fog_range.w>0.5 || rt_control.scene.x==0u || rt_control.tuning.x<=0.0 { return road_ray_background(ray); }
    let result=trace_environment(world,normal,ray,max(0.03,footprint*0.1),road_control.z);
    if !result.found { return road_ray_background(ray); }
    let fade=1.0-smoothstep(road_control.z*(1.0-road_control.w),road_control.z,result.distance);
    let weight=fade*rt_control.tuning.x*mirror;
    let traced=clamp(result.radiance,vec3(0.0),vec3(mix(1.0,4.0,shadow_data.local_options.w)));
    if weight>=1.0 { return traced; }
    return mix(road_ray_background(ray),traced,weight);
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
// already, must not get it a second time.
fn rt_own_light(c:vec3<f32>)->vec3<f32> { return c/sqrt(mix(vec3(1.0),vec3(0.30,0.35,0.45),shadow_data.local_options.w)); }

fn rt_hit_environment(position:vec3<f32>,direction:vec3<f32>,roughness:f32)->vec3<f32> {
    return road_probe_at(position,direction,roughness);
}

// At night a hit is lit as the raster lights it: the tint over the sky, then the lamps around it. Without this a dark
// building that no pixel shows is brighter in a puddle than it is itself.
fn rt_hit_lit(lit:vec3<f32>,albedo:vec3<f32>,position:vec3<f32>,n:vec3<f32>)->vec3<f32> {
    let level=shadow_data.local_options.w;
    if level<=0.0 { return lit; }
    return rt_own_light(lit*mix(vec3(1.0),vec3(0.30,0.35,0.45),level)+albedo*local_lighting(position,n));
}
fn rt_body_lit(lit:vec3<f32>,albedo:vec3<f32>,position:vec3<f32>,n:vec3<f32>,sun:f32)->vec3<f32> { return lit; }
