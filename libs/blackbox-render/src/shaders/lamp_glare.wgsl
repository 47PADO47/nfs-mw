// The source and its internal reflection share one visibility test in screen space.
@group(0) @binding(0) var scene_depth: texture_depth_2d;
struct Output {
    @builtin(position) clip: vec4<f32>,
    @location(0) p: vec2<f32>,
    @location(1) @interpolate(flat) colour: vec3<f32>,
    @location(2) @interpolate(flat) ghost: u32,
};
@vertex fn vs(@builtin(vertex_index) i:u32, @location(0) centre:vec4<f32>,
              @location(1) colour:vec4<f32>) -> Output {
    let corners=array(vec2(-1.,-1.),vec2(1.,-1.),vec2(1.,1.),vec2(-1.,-1.),vec2(1.,1.),vec2(-1.,1.));
    let size=vec2<f32>(textureDimensions(scene_depth));
    let pixel=(centre.xy*vec2(0.5,-0.5)+0.5)*size;
    let step_px=clamp(centre.w*size.y*0.36,1.0,6.0);
    var visible=0.0;
    for(var y=-1;y<=1;y++){for(var x=-1;x<=1;x++){
        let at=vec2<i32>(clamp(pixel+vec2<f32>(f32(x),f32(y))*step_px,vec2(0.),size-1.0));
        let d=textureLoad(scene_depth,at,0);
        visible+=1.0-smoothstep(centre.z,centre.z*1.005,d);
    }}
    let ghost=i>=6u;
    let point=corners[i%6u];
    let distance=length(centre.xy);
    let extent=select(vec2(0.60,1.0)*(0.030+centre.w*3.1),vec2(0.034+centre.w*1.4),ghost);
    let offset=point*extent*2.0*vec2(size.y/size.x,1.0);
    let origin=centre.xy*select(1.0,-0.69,ghost);
    let weight=select(1.0,smoothstep(0.20,0.76,distance),ghost)*visible/9.0;
    var out:Output;
    out.clip=vec4(origin+offset,0.,1.);
    if weight<0.001 {out.clip=vec4(2.,2.,0.,1.);}
    out.p=point;
    out.colour=colour.rgb*(colour.a*weight);
    out.ghost=u32(ghost);
    return out;
}

@fragment fn fs(in:Output) -> @location(0) vec4<f32> {
    let p=in.p;
    let r2=dot(p,p);
    let fade=1.0-smoothstep(0.48,1.0,r2);
    if in.ghost!=0u {
        let rim=exp(-38.0*(r2-0.27)*(r2-0.27));
        let tint=in.colour*vec3(0.52,0.90,1.0);
        return vec4(tint*(0.050*exp(-4.0*r2)+0.011*rim)*fade,0.);
    }
    let shaft=exp(-230.0*p.x*p.x-3.8*p.y*p.y);
    let halo=exp(-5.0*r2);
    let core=exp(-126.0*r2);
    return vec4((in.colour*(0.30*shaft+0.087*halo)+sqrt(in.colour)*core*0.28)*fade,0.);
}
