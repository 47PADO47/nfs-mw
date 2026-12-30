// Local lights (street lamps, headlights) on a receiver: their shadow maps, light grid and highlights. Appended to
// `shadow_receiver.wgsl` by `shadow_receiver_source`, whose `shadow_data`, sampler and `SHADOW_GROUP` it shares.
// Direct local lighting only. Authored/prelit colour is not used as a light source.
@group(SHADOW_GROUP) @binding(8) var local_shadow_map: texture_depth_2d_array;
fn local_shadow_visibility(uv:vec2<f32>,depth:f32,index:u32)->f32 {
    let radius=shadow_data.local_options.z;
    let layer=i32(shadow_data.local_layers[index/4u][index%4u]);
    if radius<=0.0 {
        return textureSampleCompareLevel(local_shadow_map,shadow_sampler,uv,layer,depth);
    }
    // A 3x3 tent (1,2,1)/4 of bilinear compares spaced `radius` texels, folded into four bilinear compares. At one texel
    // each pair of its four texels per axis is one tap at its weighted centre (exact); narrower, the taps move towards
    // the centre; wider, two taps per axis at the old filter's variance approximate it (a slightly softer edge).
    let size=vec2<f32>(textureDimensions(local_shadow_map));
    let p=uv*size-0.5; let f=fract(p);
    var lo=p-vec2(radius*0.70710678); var hi=p+vec2(radius*0.70710678);
    var a=vec2(0.5);
    if radius<=1.0 {
        a=0.75-0.5*f;
        lo=p+(-1.0-f+(2.0-f)/(3.0-2.0*f))*radius; hi=p+(1.0-f+f/(1.0+2.0*f))*radius;
    }
    let b=1.0-a;
    lo=(lo+0.5)/size; hi=(hi+0.5)/size;
    return a.x*a.y*textureSampleCompareLevel(local_shadow_map,shadow_sampler,lo,layer,depth)
        +b.x*a.y*textureSampleCompareLevel(local_shadow_map,shadow_sampler,vec2(hi.x,lo.y),layer,depth)
        +a.x*b.y*textureSampleCompareLevel(local_shadow_map,shadow_sampler,vec2(lo.x,hi.y),layer,depth)
        +b.x*b.y*textureSampleCompareLevel(local_shadow_map,shadow_sampler,hi,layer,depth);
}
// A 32x32 world-space grid fitted to the selected light spheres (origin tuning.yz, cell
// edge tuning.w) stores conservative light masks. It covers every light, so a receiver
// outside it, in any view, is beyond the reach of all of them.
fn local_light_mask(world:vec3<f32>, bucket:u32)->u32 {
    let cell=vec2<i32>(floor((world.xy-shadow_data.local_tuning.yz)/max(shadow_data.local_tuning.w,0.001)));
    if any(cell<vec2(0)) || any(cell>=vec2(32)) { return 0u; }
    return shadow_data.local_grid[u32(cell.y*32+cell.x)+(bucket/4u)*1024u][bucket%4u];
}
// The 32-light words in use.
fn local_light_buckets()->u32 { return (u32(shadow_data.local_options.x)+31u)/32u; }
// Angular intensity map in the lamp frame. The right-hand shoulder rises
// slightly above the oncoming side. Both ordinary and retroreflective receivers
// sample the same hotspot, lateral fill and cutoff.
fn cutoff_gain(ray:vec3<f32>,axis:vec3<f32>,plane:vec4<f32>)->f32 {
    let h=dot(ray,plane.xyz);
    if plane.w==1.0 || plane.w==3.0 { return 1.0-smoothstep(0.10,0.30,h); }
    let right=normalize(cross(axis,plane.xyz));
    let side=dot(ray,right);
    let step_up=0.075*smoothstep(-0.02,0.13,side);
    // Keep the dipped break and passenger-side rise. Feather its bright edge, with
    // a weak upper fringe so a nearby vertical surface does not show a hard stripe.
    let height=h-step_up;
    let cutoff=1.0-mix(smoothstep(0.09,0.31,height),smoothstep(0.18,0.48,height),0.07);
    let hotspot=vec2((side-0.065)*4.4,(h-0.10)*4.2);
    let fill=vec2((side-0.10)*1.8,(h+0.12)*1.3);
    return cutoff*(0.43+0.49*exp2(-dot(fill,fill))+0.60*exp2(-dot(hotspot,hotspot)));
}
fn local_lighting(world:vec3<f32>,normal:vec3<f32>)->vec3<f32> {
    return local_lights(world,normal,vec3(0.0),0.0,normal,0.0,0.0,0.0,vec2(0.0)).diffuse;
}

// Dielectric GGX directional response, with correlated Smith visibility and Schlick Fresnel.
// alpha2 is perceptual roughness to the fourth power, optionally widened by a pixel footprint.
fn world_highlight(n:vec3<f32>,v:vec3<f32>,l:vec3<f32>,alpha2:f32)->f32 {
    let nl=dot(n,l);
    let nv=dot(n,v);
    if nl<=0.0 || nv<=0.0 { return 0.0; }
    let h=(l+v)/max(length(l+v),1e-4);
    let nh=clamp(dot(n,h),0.0,1.0);
    let vh=clamp(dot(v,h),0.0,1.0);
    let denominator=1.0+nh*nh*(alpha2-1.0);
    let distribution=alpha2/(3.14159265*denominator*denominator);
    let gv=nl*sqrt(nv*nv*(1.0-alpha2)+alpha2);
    let gl=nv*sqrt(nl*nl*(1.0-alpha2)+alpha2);
    let edge=1.0-vh;
    let fresnel=0.04+0.96*edge*edge*edge*edge*edge;
    // The world lights and their blend operate in the legacy display domain.
    return sqrt(distribution*0.5/max(gv+gl,1e-5)*fresnel*nl);
}

// The diffuse term and up to two highlights of the lights reaching a receiver, from one walk of its light list: `specular`
// uses `normal` and `power`, `glint` (skipped when `glint_power` is 0) uses `glint_normal`; all share each light's cone,
// attenuation and shadow visibility (looked up along `normal`). `size` > 0 (car paint) gives each emitter that radius
// in metres, so its mirror image grows as it nears, and leaves the glint brighter before it is compressed.
// Model the illuminated area below each rear lens in metres. A spotlight's angular cutoff
// otherwise cuts a short, almost straight line across the asphalt behind the bumper.
fn rear_pool(along: f32, distance2: f32, drop: f32) -> f32 {
    let across2 = max(0.0, distance2 - along * along);
    // Higher lamps reach the ground nearer the bumper. Leave the emitter in place
    // so the wet reflection continues to follow the lens.
    let depth = along + 0.58 * smoothstep(0.64, 1.15, drop);
    let width = 1.05 + 0.39 * max(depth, 0.0);
    let side = exp2(-0.88 * across2 / (width * width));
    let front = smoothstep(-0.82, 1.12, depth - 0.16 * across2);
    return 1.48 * side * front;
}

// A strip has a short diffuse footprint and a longer reflected image.
// Only glossy materials pick up the soft return from the nearby lit ground.
struct LocalLights { diffuse:vec3<f32>, specular:vec3<f32>, glint:vec3<f32>, returned:vec3<f32> };

// Project the finite segment along the eye direction on the road. Measure
// across it in metres, but along it in reflection angle. Ripple normals
// move and break up the streak while the footprint stays fixed on the road.
fn strip_reflection(delta:vec3<f32>, line:vec4<f32>, up:vec3<f32>, v:vec3<f32>,
                    g:vec3<f32>, height:f32, wet:vec2<f32>, range:f32)->f32 {
    let nv = dot(up,v);
    let tangent = v-up*nv;
    let grazing = length(tangent);
    let toward = tangent/max(grazing,0.001);
    let across = cross(up,toward);
    let span = dot(across,line.xyz);
    let projected = -dot(across,delta)*span/(span*span+0.0025);
    let nearest = -dot(delta,line.xyz);
    let s = mix(nearest,projected,smoothstep(0.02,0.18,abs(span)));
    let ray = delta+line.xyz*clamp(s,-line.w,line.w);
    let along = -dot(ray,toward);
    if along <= 0.0 || along >= range { return 0.0; }
    let distance = length(ray);
    let reflection = reflect(-v,g);
    let miss = ray - reflection*dot(ray,reflection);
    let side = dot(miss,across);
    let width = 0.035+0.035*distance;
    let lateral = 1.0/(1.0+side*side/(width*width));
    let elevation = height/max(0.05,distance)-dot(reflection,up);
    let vertical = 1.0/(1.0+elevation*elevation*mix(5.0,22.0,wet.y));
    let fade = smoothstep(0.0,0.23,along)*(1.0-smoothstep(0.18*range,range,distance));
    // On a film the reflected strip breaks up along the road grain.
    // Pools carry a brighter, narrower image of the whole length.
    let film = wet.x*(0.085+0.095*wet.y)*grazing*grazing;
    return film*fade*vertical*vertical*lateral*lateral/(1.0+0.35*along);
}

fn local_lights(world:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,power:f32,
    glint_normal:vec3<f32>,glint_power:f32,alpha2:f32,size:f32,wet:vec2<f32>)->LocalLights {
    return surface_lights(world,normal,view,power,glint_normal,glint_power,alpha2,size,wet,false);
}

fn surface_lights(world:vec3<f32>,normal:vec3<f32>,view:vec3<f32>,power:f32,
    glint_normal:vec3<f32>,glint_power:f32,alpha2:f32,size:f32,wet:vec2<f32>,glossy:bool)->LocalLights {
    var result=LocalLights();
    var strip_core=vec3(0.0);
    if shadow_data.local_options.x<0.5 { return result; }
    let shiny=power>0.0 && shadow_data.local_tuning.x>0.0;
    let glinting=shiny && glint_power>0.0;
    let n=normal/max(length(normal),0.0001);
    let g=glint_normal/max(length(glint_normal),0.0001);
    let v=view/max(length(view),0.0001);
    let wet_stretch=wet.x;
    let pool_mirror=wet.y;
    let reflected=reflect(-v,g);
    // The projected view gives wet highlights a common long axis on this receiver.
    // At normal incidence the direction vanishes and the lobe becomes circular.
    let tangent=v-g*dot(v,g);
    let stretch_axis=tangent*inverseSqrt(max(dot(tangent,tangent),0.01));
    let buckets=local_light_buckets();
    for(var bucket=0u;bucket<buckets;bucket++) {
      var mask=local_light_mask(world,bucket);
      loop {
        if mask==0u { break; }
        let bit=firstTrailingBit(mask);
        mask &= mask-1u;
        let i=bucket*32u+bit;
        if i>=u32(shadow_data.local_options.x) { continue; }
        let light=shadow_data.local_positions[i];
        let delta=light.xyz-world; let distance2=dot(delta,delta);
        if distance2<=0.000001 || distance2>=light.w*light.w { continue; }
        if shadow_data.local_uppers[i].w < -1.5 {
            let line = shadow_data.local_directions[i];
            let diffused = shadow_data.local_uppers[i].w < -2.5;
            let along = dot(delta,line.xyz);
            // The end caps of a clear tube shade the ground beyond its ends.
            // Feather the cutoff so the pool still wraps up to the tire.
            let ends = select(1.0-smoothstep(0.0,0.26,abs(along)-line.w),1.0,diffused);
            let source = shadow_data.local_colors[i];
            let flux = vec4(source.rgb*ends,source.w);
            let up = shadow_data.local_uppers[i].xyz;
            let offset = delta-line.xyz*clamp(along,-line.w,line.w);
            let r2 = dot(offset,offset);
            if r2 >= flux.w*flux.w { continue; }
            let height = dot(offset,up);
            // The tube is shielded from the assembly it is attached to.
            // Let inward-facing edges catch a little bounce, never the road hotspot.
            if glossy {
                let lip = smoothstep(-0.09,0.035,height)*(1.0-smoothstep(0.04,0.32,r2));
                let inward = saturate(dot(n,offset)*inverseSqrt(0.01+r2));
                result.returned += flux.rgb*(lip*(0.003+0.026*inward));
                continue;
            }
            let facing_up = dot(n,up);
            if glinting && wet_stretch>0.0 && height>0.0 && facing_up>0.4 {
                let streak = strip_reflection(delta,line,up,v,g,height,wet,flux.w);
                result.glint += flux.rgb*(streak*smoothstep(0.4,0.85,facing_up));
            }
            // The broad-phase sphere also covers wet streaks. Keep the
            // direct pool tight even when more power is sent to the tube.
            if r2 >= 1.8 { continue; }
            let radial = sqrt(max(r2-height*height,0.0));
            // A recessed strip throws a narrow band. Let the beam open
            // with clearance, then attenuate the fringe before the cutoff.
            let radius = clamp(select(0.29,0.68,diffused)+height,0.36,1.15);
            let skirt = 1.0-smoothstep(0.12*radius,radius,radial);
            let incidence = clamp(dot(n,offset)*inverseSqrt(0.04+r2),0.0,1.0);
            let cover = smoothstep(-0.15,0.12,height);
            let gain = mix(0.12,1.0,cover*mix(0.38,1.0,abs(facing_up)));
            let falloff = skirt*(1.0-smoothstep(0.70,1.8,r2))/(1.0+8.0*radial*radial+4.0*height*height);
            let ground = smoothstep(0.50,0.90,facing_up)*smoothstep(0.02,0.13,height);
            result.diffuse += flux.rgb*(gain*falloff*mix(1.0,0.58,ground)*(mix(0.12,0.86,cover)+0.88*incidence));
            // The narrow pool directly below a tube needs its own headroom:
            // compressing it with the outer pool flattens both to the same level.
            // Keep the receiver's texture and let only the center approach white.
            let width = select(0.075,0.28,diffused)+0.20*max(0.0,height);
            let focus = width*width/(width*width+radial*radial);
            let peak = max(flux.r,max(flux.g,flux.b));
            let hot = flux.rgb*0.60+vec3(peak*1.7*focus*focus);
            let core = select(hot,flux.rgb*0.23,diffused);
            strip_core += core*(ground*focus*focus*falloff);
            continue;
        }
        let d=sqrt(distance2);
        let l=delta/d;
        let lambert=max(dot(n,l),0.0);
        let facing=dot(-l,shadow_data.local_directions[i].xyz);
        var cone=smoothstep(shadow_data.local_directions[i].w,shadow_data.local_colors[i].w,facing);
        let beam_mode = shadow_data.local_uppers[i].w;
        if beam_mode < -0.5 { cone = rear_pool(facing*d, distance2, delta.z); }
        // Only a specular image of the emitter can contribute outside its beam.
        // Do this before the projector profile, half-vector and GGX evaluation.
        let side_min=select(-0.1,-0.7,size>0.0);
        if cone<=0.0 && (!glinting || facing<=side_min) { continue; }
        var spill=0.0;
        if beam_mode==2.0 || beam_mode==4.0 {
            // Approximate faint reflected light above a dipped projector at close range.
            // Confine it to diffuse, upright receivers inside the visible cone.
            let height=dot(-l,shadow_data.local_uppers[i].xyz);
            let near_wall=(1.0-smoothstep(5.0,18.0,d))*(1.0-smoothstep(0.35,0.8,abs(n.z)));
            spill=0.19*cone*near_wall*(1.0-smoothstep(0.30,1.65,height));
        }
        if shadow_data.local_uppers[i].w>0.5 {
            cone*=cutoff_gain(-l,shadow_data.local_directions[i].xyz,shadow_data.local_uppers[i]);
        }
        let half_sum=l+v;
        let h=half_sum/max(length(half_sum),0.0001);
        var highlight=0.0;
        var glint=0.0;
        if shiny && cone>0.0 && lambert>0.0 {
            if alpha2>0.0 { highlight=world_highlight(n,v,l,alpha2); }
            else { highlight=pow(max(dot(n,h),0.0),max(power,1.0))*lambert; }
        }
        // A glint is the mirrored emitter. A street lamp's bulb stays visible a little outside its beam, from the side;
        // a headlight (it has an upper cutoff) barely shows outside its beam and never from behind.
        // Car paint (`size` > 0) sees a lamp's lantern head from level with it, too.
        let side=select(select(0.5,0.8,size>0.0),0.05,shadow_data.local_uppers[i].w>0.5);
        let emitter=max(cone,side*smoothstep(side_min,select(0.4,0.2,size>0.0),facing));
        // A mirror image keeps the emitter's brightness at any distance; only its size changes. The lobe's peak is
        // therefore not scaled by how much light reaches the surface, so a light next to the road does not saturate
        // into a broad white patch and a distant lamp still leaves a visible streak.
        if glinting {
            var lobe=max(glint_power,1.0);
            if size>0.0 {
                // The emitter's angular radius, halved for the half vector, widens the lobe (headlights are smaller).
                let radius=size*select(1.0,0.5,shadow_data.local_uppers[i].w>0.5)/(2.0*d);
                lobe=1.0/(1.0/lobe+radius*radius);
            }
            let alignment=clamp(dot(g,h),0.0,1.0);
            var shape=pow(alignment,lobe);
            if wet_stretch>0.0 {
                // Peak-normalized anisotropic GGX profile. A tight core rides on a
                // longer, less intense skirt that follows the road toward the eye.
                let along=dot(h,stretch_axis);
                let nh2=alignment*alignment;
                let across2=max(0.0,1.0-nh2-along*along);
                let q=1.0+lobe*(0.76*across2+0.058*along*along);
                let streak=nh2/(q*q);
                shape=mix(shape,streak*(1.3+0.55*streak),wet_stretch);
                if pool_mirror>0.0 && dot(g,l)>0.0 && dot(g,v)>0.0 {
                    // Measure the angular miss in reflection space. This keeps
                    // the image of the lamp compact even at grazing angles.
                    // Combine its radius in metres with residual normal variance.
                    let radius=select(0.22,0.11,shadow_data.local_uppers[i].w>0.5);
                    let width2=radius*radius/distance2+0.08/lobe;
                    let miss=reflected-l;
                    let core=width2/(width2+dot(miss,miss));
                    shape=mix(shape,0.38*shape+12.0*core*core,pool_mirror);
                }
            }
            if size>0.0 {
                // Compact highlight riding on the clear coat. The same angular-size
                // and normal-variance limits as the base lobe keep it stable in motion.
                shape+=shape*shape*shape*0.68*shadow_data.local_options.w;
            }
            glint=shape*select(0.35,1.0,size>0.0)*emitter;
        }
        let diffuse_cone=max(cone,spill);
        let lit=lambert*diffuse_cone>0.0;
        let lit_highlight=highlight*cone>=0.0001;
        let lit_glint=glint>=0.0001;
        if !(lit || lit_highlight || lit_glint) { continue; }
        var visibility=1.0;
        if i<u32(shadow_data.local_options.y) && shadow_data.local_weights[i/4u][i%4u]>0.0 {
            let projected=shadow_data.local_matrices[i]*vec4(world+n*0.012,1.0);
            let p=projected.xyz/max(projected.w,1e-6);
            let uv=p.xy*vec2(0.5,-0.5)+0.5;
            let outside=projected.w<=0.0 || p.z<0.0 || p.z>1.0 || any(uv<vec2(0.0)) || any(uv>vec2(1.0));
            // Outside the shadow frustum only an emitter glint remains (the beam's own terms end at its cone).
            if outside && (lit || lit_highlight) { continue; }
            if !outside {
                visibility=mix(1.0,local_shadow_visibility(uv,p.z-0.00003,i),shadow_data.local_weights[i/4u][i%4u]);
            }
        }
        let reach=max(1.0-distance2/(light.w*light.w),0.0);
        let falloff=reach*reach/(1.0+0.04*distance2);
        let colour=shadow_data.local_colors[i].rgb*(falloff*visibility);
        if lit {
            result.diffuse+=colour*(lambert*diffuse_cone);
            // A narrow forward lobe fills the road beyond the near pool. Keep the
            // cutoff, shadow and smooth range fade, without boosting mirror glints.
            if beam_mode>2.5 {
                let focus=smoothstep(0.915,0.998,facing)*smoothstep(3.0,15.0,d);
                let core=focus*reach*reach/(1.0+0.0016*distance2);
                let receiver=lambert/(1.0+4.0*lambert);
                result.diffuse+=shadow_data.local_colors[i].rgb*(1.55*receiver*cone*core*visibility);
            }
        }
        if lit_highlight { result.specular+=colour*(highlight*cone); }
        // The emitter term carries its own cone and fades gently with distance (a lamp far down the road still streaks).
        // On car paint the lamp's size already shrinks it with distance; only the light's reach fades it out.
        // Water reflects a compact source farther than the diffuse pool below it.
        let glint_falloff=select(reach/(1.0+mix(0.02,0.002,wet_stretch)*distance2),smoothstep(0.0,0.3,reach),size>0.0);
        if lit_glint { result.glint+=shadow_data.local_colors[i].rgb*(glint_falloff*visibility*glint); }
      }
    }
    result.diffuse=result.diffuse/(vec3(1.0)+result.diffuse*0.65);
    result.diffuse+=strip_core/(vec3(1.0)+strip_core*0.20);
    result.specular=result.specular/(vec3(1.0)+result.specular*0.65)*shadow_data.local_tuning.x;
    result.glint=result.glint/(vec3(1.0)+result.glint*select(0.65,0.2,size>0.0))*shadow_data.local_tuning.x;
    return result;
}

const RETRO_PAINT = 0u;
const RETRO_STUD = 1u;
const RETRO_SHEET = 2u;

// Incident light returned toward the observer by a retroreflective surface.
fn retro_incident(world: vec3<f32>, normal: vec3<f32>, view: vec3<f32>, width: f32, kind: u32) -> vec3<f32> {
    let v = view / max(length(view), 1e-5);
    let nn = normal / max(length(normal), 1e-5);
    var sum = vec3(0.0);
    let buckets = local_light_buckets();
    for (var bucket = 0u; bucket < buckets; bucket++) {
      var mask = local_light_mask(world, bucket);
      loop {
        if mask == 0u { break; }
        let bit = firstTrailingBit(mask);
        mask &= mask - 1u;
        let i = bucket * 32u + bit;
        if i >= u32(shadow_data.local_options.x) { continue; }
        let source = shadow_data.local_positions[i];
        let delta = source.xyz - world;
        let distance2 = dot(delta, delta);
        if distance2 <= 0.000001 || distance2 >= source.w * source.w { continue; }
        let d = sqrt(distance2);
        let l = delta / d;
        let along = dot(l, v);
        let upper = shadow_data.local_uppers[i];
        if upper.w < -1.5 { continue; }
        if kind == RETRO_STUD && upper.w < 0.5 { continue; }
        if kind == RETRO_SHEET && upper.w < 2.5 { continue; }
        if along < 1.0 - 6.0 * width || dot(nn, l) <= 0.0 { continue; }
        var cone = smoothstep(shadow_data.local_directions[i].w, shadow_data.local_colors[i].w,
            dot(-l, shadow_data.local_directions[i].xyz));
        if upper.w > 0.5 {
            var profile = cutoff_gain(-l,shadow_data.local_directions[i].xyz,upper);
            if kind == RETRO_SHEET {
                // Weak spill above the dipped cutoff reaches overhead panels within the headlamp cone.
                // The long-throw cutoff plane encodes vertical slope at 3.2 units per radian.
                // High gantries on a descent can sit 20 degrees above the dipped axis at 40 m.
                let spill = 0.22 * (1.0 - smoothstep(0.78, 1.94, dot(-l,upper.xyz)));
                profile = max(profile, spill) * smoothstep(0.12, 0.84, dot(nn,l)) * smoothstep(5.0, 17.0, d);
            }
            cone *= profile;
        }
        if cone <= 0.0 { continue; }
        var visibility = 1.0;
        if i < u32(shadow_data.local_options.y) && shadow_data.local_weights[i / 4u][i % 4u] > 0.0 {
            let projected = shadow_data.local_matrices[i] * vec4(world + nn * 0.012, 1.0);
            let p = projected.xyz / max(projected.w, 1e-6);
            let uv = p.xy * vec2(0.5, -0.5) + 0.5;
            let outside = projected.w <= 0.0 || p.z < 0.0 || p.z > 1.0 || any(uv < vec2(0.0)) || any(uv > vec2(1.0));
            if outside { continue; }
            visibility = mix(1.0, local_shadow_visibility(uv, p.z - 0.00003, i), shadow_data.local_weights[i / 4u][i % 4u]);
        }
        let falloff = pow(max(1.0 - distance2 / (source.w * source.w), 0.0), 2.0) / (1.0 + 0.04 * distance2);
        let lobe = exp(-(1.0 - along) / width);
        sum += shadow_data.local_colors[i].rgb * (cone * falloff * visibility * lobe);
      }
    }
    return sum;
}

// Recover the low bits below the rain finish in TextureVariation::layer_code.
fn sheet_return(layers: f32, world: vec3<f32>, normal: vec3<f32>, eye: vec3<f32>, ink: vec3<f32>, lit: vec3<f32>) -> vec3<f32> {
    let grade = fract(max(-layers, 0.0) * 8.0);
    let night = shadow_data.local_options.w;
    if grade == 0.0 || night <= 0.0 || shadow_data.local_options.x < 0.5 { return vec3(0.0); }
    let incident = retro_incident(world, normal, eye, 0.0028, RETRO_SHEET);
    var strength = night * select(0.68, 1.0, grade > 0.2);
    if shadow_data.wet.x > 0.0 {
        strength *= 1.0 - 0.16 * shadow_data.wet.x;
    }
    // Preserve the print and roll off below white even where the ordinary beam already lights the panel.
    let gain = 240.0 * incident;
    let headroom = max(vec3(0.94) - lit, vec3(0.0));
    return headroom * strength * ink * gain / (1.0 + gain);
}
