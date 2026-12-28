// Main-view lens artwork. Test visibility at the solar source, not across the glare quad.
struct Params { sun:vec4<f32>, screen:vec4<f32>, colour:vec4<f32>, layer:vec4<f32>, cloud_uv:vec4<f32> };
@group(0) @binding(0) var<uniform> params:Params;
@group(0) @binding(1) var scene_depth:texture_depth_2d;
@group(0) @binding(2) var cloud_map:texture_2d<f32>;
@group(1) @binding(0) var artwork:texture_2d<f32>;
@group(1) @binding(1) var art_sampler:sampler;
struct Out { @builtin(position) position:vec4<f32>,@location(0) uv:vec2<f32>,@location(1) @interpolate(flat) visibility:f32 };
fn cloud_visibility()->f32 {
    if params.screen.w<0.5 {return params.layer.w;}
    let size=vec2<i32>(textureDimensions(cloud_map));let p=params.cloud_uv.xy*vec2<f32>(size)-0.5;let f=fract(p);let base=vec2<i32>(floor(p));
    var sum=0.0;
    for(var y=0;y<=1;y++){for(var x=0;x<=1;x++) {
        let q=clamp(base+vec2(x,y),vec2(0),size-vec2(1));let w=select(1.0-f,f,vec2(x,y)!=vec2(0));
        sum+=textureLoad(cloud_map,q,0).a*w.x*w.y;
    }}
    return clamp(sum,0.0,1.0);
}
@vertex fn vs(@builtin(vertex_index)i:u32)->Out {
    let corners=array<vec2<f32>,6>(vec2(-1.0,-1.0),vec2(1.0,-1.0),vec2(1.0,1.0),vec2(-1.0,-1.0),vec2(1.0,1.0),vec2(-1.0,1.0));
    let uv=params.sun.xy*vec2(0.5,-0.5)+0.5;let size=vec2<i32>(params.screen.xy);
    var visibility=0.0;
    for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++) {
        let p=vec2<i32>(uv*params.screen.xy+vec2<f32>(f32(x),f32(y))*params.screen.z);
        if any(p<vec2(0))||any(p>=size){continue;}
        if textureLoad(scene_depth,p,0)<=0.0 {visibility+=1.0/9.0;}
    }}
    visibility*=cloud_visibility()*params.sun.w;
    var out:Out;out.uv=corners[i]*vec2(0.5,-0.5)+0.5;out.visibility=visibility;
    // The point of the picture where the sun is stands on the sun; the lens and the veil have it in their middle.
    let c=corners[i]-vec2(params.cloud_uv.z*2.0-1.0,1.0-params.cloud_uv.w*2.0);let angle=params.layer.z;let rotated=vec2(c.x*cos(angle)-c.y*sin(angle),c.x*sin(angle)+c.y*cos(angle));
    let offset=rotated*params.layer.x*2.0*vec2(params.screen.y/params.screen.x,1.0);
    out.position=vec4(params.sun.xy+offset,0.0,1.0);
    if visibility<0.001 {out.position=vec4(2.0,2.0,0.0,1.0);}
    return out;
}
fn ray_strength(cell:f32)->f32 {
    let h=fract(sin(cell*78.233+11.7)*43758.5453);
    return h*h*h;
}
// Fine rays of uneven strength round the sun, the same in every frame.
fn fine_rays(p:vec2<f32>)->f32 {
    let count=72.0;
    let turn=(atan2(p.y,p.x)/6.2831853+0.5)*count;
    let cell=floor(turn);let f=fract(turn);
    return mix(ray_strength(cell),ray_strength((cell+1.0)%count),f*f*(3.0-2.0*f));
}
// Three blades through the sun: the upright one is the longest.
fn blades(p:vec2<f32>)->f32 {
    var sum=0.0;
    for(var i=0;i<3;i++) {
        let angle=1.5707963+f32(i)*1.0471976;let along=vec2(cos(angle),sin(angle));
        let l=abs(dot(p,along));let d=dot(p,vec2(-along.y,along.x));
        let width=0.0055*(1.0-0.6*min(l,1.0));
        sum+=exp(-d*d/(width*width))*exp(-l*select(11.0,6.5,i==0))*select(0.55,1.0,i==0);
    }
    return sum;
}
fn lens_glare(p:vec2<f32>,tint:vec3<f32>)->vec3<f32> {
    let r=length(p);
    let fade=1.0-smoothstep(0.55,1.0,r);
    let core=exp(-r*r*1100.0);
    let halo=0.42*exp(-r*17.0)+0.085*exp(-r*5.0);
    let rays=0.30*fine_rays(p)*exp(-r*10.0)*smoothstep(0.01,0.06,r);
    // White at the sun, the colour of its light further out.
    let warm=mix(vec3(1.0),tint*tint,smoothstep(0.02,0.35,r));
    return (vec3(core)+warm*(halo+rays+0.42*blades(p)))*fade;
}
@fragment fn fs(in:Out)->@location(0)vec4<f32> {
    if params.sun.z > 1.5 {
        return vec4(lens_glare(in.uv*2.0-1.0,params.colour.rgb)*params.colour.a*params.layer.y*in.visibility,0.0);
    }
    if params.sun.z > 0.5 {
        let r = length(in.uv * 2.0 - 1.0);
        let edge = 1.0 - smoothstep(0.85, 1.0, max(abs(params.sun.x),abs(params.sun.y)));
        let falloff = exp(-4.5*r*r) * (1.0-smoothstep(0.7,1.0,r));
        return vec4(params.colour.rgb * params.colour.a * params.layer.y * in.visibility * falloff * edge, 0.0);
    }
    let art=textureSample(artwork,art_sampler,in.uv);
    return vec4(art.rgb*art.a*params.colour.rgb*params.colour.a*params.layer.y*in.visibility,0.0);
}
