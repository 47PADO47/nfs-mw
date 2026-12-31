// The light under a car as one soft shape: tubes hidden below the floor light the ground between the wheels, and the
// body's outline decides how much of it gets out. It is brightest under the car and only ever falls going outwards, so
// the bodywork cuts it off at its brightest. Appended with `local_lights.wgsl`, which calls it once per car.
struct Underbody { pool:vec3<f32>, glint:vec3<f32>, body:vec3<f32> };

fn soft_step(x:f32)->f32 { return 1.0/(1.0+exp(clamp(x,-30.0,30.0))); }

// The road under the glow. The asphalt's black pits would punch holes in so strong a light: keep the picture of the
// road (paint, leaves, cracks), with most of its fine contrast taken out.
fn pool_albedo(albedo:vec3<f32>)->vec3<f32> { return mix(vec3(0.24),albedo,0.35); }

// What the tyre standing at `m` (x along the car, y outwards, metres) leaves of the light around it.
fn tyre_shade(m:vec2<f32>,radius:f32)->f32 {
    let patch_size=vec2(0.50*radius,0.15);
    let touch=exp(-dot(m/patch_size,m/patch_size));
    let spread=0.50*radius+0.45*max(m.y,0.0);
    let behind=smoothstep(-0.05,0.16,m.y)*exp(-m.x*m.x/(spread*spread));
    return (1.0-0.88*touch)*(1.0-0.42*behind);
}

fn underbody_light(i:u32,world:vec3<f32>,n:vec3<f32>,v:vec3<f32>,g:vec3<f32>,wet:vec2<f32>,car:bool)->Underbody {
    var out=Underbody();
    let axis=shadow_data.local_directions[i].xyz;
    let up=shadow_data.local_uppers[i].xyz;
    let left=cross(up,axis);
    let half=vec2(shadow_data.local_directions[i].w,shadow_data.local_colors[i].w);
    // Second record: wheels (front x, rear x, outer face front and rear), gains (sides, front, rear) and sweep, tyre
    // radius and the floor's height over level ground.
    let wheels=shadow_data.local_positions[i+1u];
    let gains=shadow_data.local_directions[i+1u];
    let radius=shadow_data.local_colors[i+1u].x;
    let clearance=shadow_data.local_colors[i+1u].y;
    let p=world-shadow_data.local_positions[i].xyz;
    let q=vec2(dot(p,axis),dot(p,left));
    let z=dot(p,up);
    let edge=abs(q)-half;
    // Between the wheels the outline runs straight along the sills. Past them each end closes in one round bow, so what
    // shows below a bumper is centred on the car and stays within its width.
    let front=q.x>0.5*(wheels.x+wheels.y);
    let bow=max(half.x-select(-wheels.y,wheels.x,front)-radius,0.45);
    let cap=max(vec2(edge.x+bow,abs(q.y))/vec2(bow,half.y),vec2(0.001));
    let middle=1.0-min(cap.y*cap.y,1.0);
    // A splitter reaches out over the light in front, so there the middle comes a little further forward. Behind the
    // car it stays close to the bumper.
    let reach=vec2(bow+select(-0.045,0.10,front)*middle,half.y);
    let bent=vec2(cap.x*bow/reach.x,cap.y);
    let round=length(bent);
    let sd=(round-1.0)*round/length(bent/reach);
    if sd>1.6 { return out; }
    // Each side's share, by how near it is. With all sides on they add up to one everywhere.
    let along=max(edge.x,0.0); let across=max(edge.y,0.0);
    let ahead=q.x-half.x; let back=q.x+half.x;
    let away=vec3(0.12)+vec3(along*along+edge.y*edge.y,ahead*ahead+across*across,back*back+across*across);
    let near=1.0/(away*away);
    let end=smoothstep(0.0,0.7,cap.x);
    let share=mix(near/(near.x+near.y+near.z),vec3(0.0,select(vec2(0.0,1.0),vec2(1.0,0.0),front)),end);
    let flux=mix(shadow_data.local_uppers[i+1u].rgb,shadow_data.local_colors[i].rgb,share.x);
    var gain=dot(share,gains.xyz);
    let sweep=(q.x-gains.w)/0.75;
    if gains.w<100.0 { gain*=0.05+1.15*exp(-sweep*sweep); }
    if gains.w>=200.0 && gains.w<300.0 {
        // A light that runs around the car, with a soft tail behind it.
        let turn=6.2831853;
        let ahead=gains.w-200.0-atan2(q.y/half.y,q.x/half.x);
        let behind=ahead-turn*floor(ahead/turn);
        gain*=0.05+1.15*max(exp(-behind/1.1),exp(-(turn-behind)/0.25));
    }
    // Strongest in the middle of an end, weaker towards its corners.
    gain*=mix(1.0,0.40+1.15*middle,end);
    let peak=max(flux.r,max(flux.g,flux.b));
    if peak*gain<=0.0 { return out; }
    let wheel=vec2(select(wheels.y,wheels.x,front),select(wheels.w,wheels.z,front));
    if car {
        // The body stays dark against the glow. Only its underside right at the bottom edge catches it, and through
        // the spokes one sees the lit inside of the wheel, not its face.
        let hub=vec2(q.x-wheel.x,z+clearance-radius);
        let lip=smoothstep(0.25,0.85,-dot(n,up))*(1.0-smoothstep(0.03,0.15,z))*step(1.12*radius,length(hub));
        let depth=wheel.y-abs(q.y);
        let face=smoothstep(0.60,0.95,dot(n,left)*sign(q.y));
        let inside=smoothstep(0.07,0.15,depth)*(1.0-smoothstep(0.74*radius,0.84*radius,length(hub)))
            *(1.0-smoothstep(0.35,0.55,depth))*(1.0-0.75*face)*(0.22+0.78*saturate(dot(n,normalize(-sign(q.x)*axis-0.7*up))));
        // The floor around the tubes, seen when the car is in the air.
        let along_sill=(1.0-end)*exp(-pow((edge.y+0.20)/0.16,2.0));
        let across_end=gains.y*select(0.0,1.0,front)+gains.z*select(1.0,0.0,front);
        let across_ends=across_end*exp(-pow((edge.x+0.35)/0.18,2.0))*(1.0-smoothstep(-0.35,-0.10,edge.y));
        let floor=smoothstep(0.30,0.90,-dot(n,up))*(1.0-smoothstep(0.10,0.28,z));
        out.body=flux*(gain*(0.055*lip+0.42*inside)+floor*(0.40*gains.x*along_sill+0.50*across_ends));
        return out;
    }
    let drop=-z;
    let lift=max(drop-clearance,0.0);
    // In the air the light spreads and thins out.
    let spread=1.0+2.2*lift;
    let ends=1.0-share.x;
    let fall=soft_step((sd-mix(-0.08,-0.07,ends)*spread)/(select(0.085,mix(0.085,0.11,ends),front)*spread))*(1.0-smoothstep(0.6,1.2,sd));
    let outward=q-clamp(q,-0.75*half,0.75*half);
    let out_dir=(axis*outward.x+left*outward.y)/max(length(outward),0.05);
    let upward=dot(n,up);
    let ground=smoothstep(0.35,0.80,upward);
    // A kerb or wall beside the car is lit from below the sill only.
    let wall=0.6*saturate(-dot(n,out_dir))*(1.0-smoothstep(-0.05,0.35,z));
    let relief=clamp(1.0-0.55*dot(n-up*upward,out_dir),0.78,1.22)*smoothstep(-0.10,0.05,drop);
    let standing=1.0-smoothstep(0.0,0.25,lift);
    let tyre=mix(1.0,tyre_shade(vec2(q.x-wheel.x,abs(q.y)-wheel.y+0.11),radius),standing);
    let amount=fall*gain*tyre*mix(wall,relief,ground)/(1.0+3.0*lift+6.0*lift*lift);
    // Near the tubes it runs to white. That part lies well under the sills, deeper below a taller car, where only a
    // low look past the bottom edge finds it.
    let between=smoothstep(wheels.y+radius-0.15,wheels.y+radius+0.40,q.x)*(1.0-smoothstep(wheels.x-radius-0.40,wheels.x-radius+0.15,q.x));
    let hot=gains.x*between*soft_step((edge.y+0.05+1.2*clearance)/0.08)
        +end*middle*0.60*soft_step((edge.x+0.10+0.4*clearance)/0.055);
    let tint=flux*(0.62*amount);
    let white=1.50*peak*amount*ground*min(hot,1.0);
    out.pool=tint/(1.0+0.18*peak*amount)+mix(flux/peak,vec3(1.0),0.75)*(white/(1.0+0.30*white));
    if wet.x>0.0 && ground>0.0 && drop>0.0 {
        // The lit gap under the car mirrored in the film: follow the reflected look to the outline and see whether it
        // passes below the floor. The film's own grain and ripples (`g`) break it up.
        let r=reflect(-v,g);
        let flat=vec2(dot(r,axis),dot(r,left));
        let run=max(length(flat),0.02);
        let dir=flat/run;
        let safe=select(vec2(-1.0),vec2(1.0),dir>=vec2(0.0))*max(abs(dir),vec2(0.001));
        let a=(-half-q)/safe; let b=(half-q)/safe;
        let enter=max(min(a.x,b.x),min(a.y,b.y));
        let leave=min(max(a.x,b.x),max(a.y,b.y));
        let t=max(enter,0.0);
        let hit=smoothstep(-0.10,0.55,leave-max(enter,0.0));
        let height=t*max(dot(r,up),0.0)/run;
        let open=1.0-smoothstep(0.3*drop,drop+0.10+0.30*t,height);
        let fade=1.0-smoothstep(0.0,1.3,t);
        let outside=smoothstep(-0.45,0.05,sd);
        out.glint=flux*(wet.x*ground*gain*tyre*hit*open*fade*fade*outside*mix(0.10,0.17,wet.y)/(1.0+3.0*lift));
    }
    return out;
}
