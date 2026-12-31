// Layered car paint, see docs/specs/layered-car-paint.md. Everything here is linear light; the caller stores the
// encoded result. The older response (`layered_material`) stays as it was and is one setting away.
fn layered_paint_on() -> bool { return shadow_data.environment.w > 1.5; }

// A clear cover: headlamp and tail lamp glass, and the panes of background cars. They keep their own artwork and take
// the reflection of glass over it.
fn clear_cover() -> bool { return layered_paint_on() && material.specular_range.w > 0.5; }

// The finish of this pixel. A clear cover is glass; matte paint joins the layers, with the printed film as its coat.
fn layered_surface(film: f32) -> vec4<f32> {
    var surface = covered_surface(film);
    if clear_cover() { return vec4<f32>(0.10, 0.0, 1.0, 6.0); }
    if layered_paint_on() && surface.w == 1.0 && material.lighting.w > 0.5 { surface.y = film * 0.82; }
    return surface;
}

// Colour and power of a lamp's reflection. Flakes and mica spread it over the panel in the colour of the paint.
fn lamp_response(authored: vec3<f32>, paint: vec3<f32>, kind: f32) -> vec4<f32> {
    if layered_paint_on() && (kind == 3.0 || kind == 4.0) {
        return vec4<f32>(0.10 + 0.85 * clamp(paint, vec3<f32>(0.0), vec3<f32>(1.0)), 10.0);
    }
    return vec4<f32>(authored, 32.0);
}

// The captured surroundings end at white, while an open sky and a sunlit wall are several times brighter than the
// paint that mirrors them. Give the bright part that range back; the night has its own (`env_lights`).
fn open_light(c: vec3<f32>) -> vec3<f32> {
    let day = 1.0 - saturate(shadow_data.local_options.w);
    let level = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return c * mix(1.0, mix(0.75, 2.8, smoothstep(0.08, 0.65, level)), day);
}

// Colour seen through a clear coat. Part of the light that leaves the pigment is turned back at the surface and
// passes it again, so a coated colour is deeper than the same pigment left bare. White stays white; most of the
// lightness is given back so that a paint keeps its own character.
fn under_coat(pigment: vec3<f32>, peak: f32, coat: f32) -> vec3<f32> {
    let turned = 0.50 * coat;
    let kept = (1.0 - turned) / (1.0 - turned * pigment);
    let brightest = (1.0 - turned) / (1.0 - turned * peak);
    return kept / mix(1.0, brightest, 0.65);
}

// The same for a sharp layer. At night the capture holds a lifted, even grey between its lamps; mirrored in a coat that
// is a haze over the colour. Hold the dark part back and let lamps and signs stand out.
fn mirrored_light(c: vec3<f32>) -> vec3<f32> {
    let night = saturate(shadow_data.local_options.w);
    let level = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
    return open_light(c) * mix(1.0, mix(0.40, 1.35, smoothstep(0.02, 0.30, level)), night);
}

// Turn a colour around the grey axis (radians), keeping its lightness.
fn turned_hue(c: vec3<f32>, angle: f32) -> vec3<f32> {
    let axis = vec3<f32>(0.57735027);
    let s = sin(angle);
    let k = cos(angle);
    return max(c * k + cross(axis, c) * s + axis * dot(axis, c) * (1.0 - k), vec3<f32>(0.0));
}

// The sun's share of one lobe. A surface lit by the rig takes its colour times the light, so a lobe is pi times its
// distribution to agree with it.
fn sun_lobe(n: vec3<f32>, v: vec3<f32>, sun: vec3<f32>, roughness: f32, f0: vec3<f32>) -> vec3<f32> {
    return PI_F * rig.color[0].xyz * surface_brdf(n, v, sun, roughness, f0);
}

fn paint_layers(n: vec3<f32>, base_nv: f32, v: vec3<f32>, sun: vec3<f32>, base: vec3<f32>,
    albedo: vec3<f32>, opacity: f32, visibility: f32, occlusion: f32, open: f32,
    local: vec3<f32>, sharp: vec3<f32>, world: vec3<f32>, coat_ray: vec3<f32>, coat_width: f32, surface: vec4<f32>) -> vec4<f32> {
    let kind = u32(surface.w + 0.1);
    if kind == 10u { return vec4<f32>(base, opacity); }
    let intensity = surface.z * open;
    let nv = saturate(dot(n, v));
    var body = paint_linear(base);
    if kind == 6u {
        // Glass reflects a few percent head on and everything edge on, whatever its tint; what it mirrors also hides
        // what is behind it.
        let env = mirrored_light(layer_environment(coat_ray, surface.x, sharp));
        let glass = 0.04 + 0.96 * pow(1.0 - nv, 5.0);
        let pane = 0.04 + 0.96 * pow(1.0 - base_nv, 5.0);
        let alpha = clamp(opacity + (1.0 - opacity) * pane, 0.0, 1.0);
        let solar = min(visibility * sun_lobe(n, v, sun, surface.x, vec3<f32>(0.04)), vec3<f32>(6.0));
        if !clear_cover() { body = min(body, paint_linear(albedo) * 0.20); }
        let through = paint_encoded(body * (1.0 - pane));
        let mirrored = paint_encoded((env * glass * intensity + solar) * occlusion);
        return vec4<f32>((through * opacity + mirrored) / max(alpha, 0.01), alpha);
    }
    let pigment = clamp(paint_linear(albedo), vec3<f32>(0.0), vec3<f32>(1.0));
    let peak = max(max(pigment.r, pigment.g), pigment.b);
    // The hue alone. Near black there is none to amplify.
    let tint = mix(vec3<f32>(1.0), pigment / max(peak, 0.004), smoothstep(0.004, 0.05, peak));

    var coat = 0.0;
    if shadow_data.options.w > 0.5 { coat = surface.y; }
    var coat_roughness = coat_width;
    var roughness = surface.x;
    // The layer below the coat: a lobe with its reflectance, how much of the sun's highlight it takes, and the
    // coloured body that scatters light underneath it.
    var f0 = vec3<f32>(0.04 * (1.0 - coat));
    var sun_share = 1.0;
    var sparkle = 1.0;
    if kind == 2u || kind == 4u || kind == 7u { body *= under_coat(pigment, peak, coat); }
    // Polished lacquer holds a smaller, harder sun than the filtered surroundings can show.
    let sun_roughness = sqrt(max(coat_roughness * coat_roughness - 0.0080, 0.0036));
    switch kind {
        case 3u: {
            // Metal flakes in a tinted lacquer. They mirror the surroundings broadly in the paint's colour, so panels
            // glow towards the light and fall off away from it. Light crosses more lacquer at a slant: a deeper hue.
            roughness = max(roughness, 0.44);
            let deep = pow(tint, vec3<f32>(1.0 + 0.5 * (1.0 - nv)));
            f0 = deep * (0.05 + 0.80 * peak);
            sun_share = 0.45;
            body *= mix(0.42, 0.62, saturate(shadow_data.local_options.w));
            sparkle = mix(1.0, oriented_glints(local, world, n, v, sun) * flake_variation(local), 0.75);
        }
        case 4u: {
            // Mica over a solid colour: a silky lobe whose hue moves with the angle. Paint with its own edge colour
            // keeps that one; plain swatches turn a little around the colour wheel.
            roughness = max(roughness, 0.36);
            let facing = material.diffuse_min.rgb + material.diffuse_range.rgb;
            let edge = max(material.diffuse_min.rgb, vec3<f32>(0.0)) / max(max(facing, material.diffuse_min.rgb), vec3<f32>(0.02));
            let flat_edge = max(edge.r, max(edge.g, edge.b)) - min(edge.r, min(edge.g, edge.b));
            let turned = turned_hue(tint, -0.15 - 0.95 * (1.0 - nv));
            let mica = mix(turned, tint * edge, saturate(3.0 * flat_edge));
            f0 = mix(vec3<f32>(1.0), mica, 0.80 + 0.15 * (1.0 - nv)) * (0.05 + 0.27 * sqrt(peak));
            sun_share = 0.55;
            body *= 0.88;
        }
        case 5u: {
            f0 = clamp(mix(vec3<f32>(0.86), pigment, 0.25), vec3<f32>(0.1), vec3<f32>(0.95));
            body = vec3<f32>(0.0);
        }
        case 11u: {
            // Chrome in a colour is still metal: no body underneath, everything it shows is mirrored.
            f0 = mix(vec3<f32>(0.94), tint, 0.86 * smoothstep(0.02, 0.2, peak)) * mix(0.42, 0.95, sqrt(peak));
            body = vec3<f32>(0.0);
        }
        case 8u: {
            f0 = mix(vec3<f32>(0.10), sqrt(pigment), 0.36);
            body *= 0.75;
            sun_share = 0.5;
            sparkle = mix(1.0, flake_variation(local * 0.62), 0.6);
        }
        case 7u: { coat_roughness = 0.12; }
        case 9u: { f0 = vec3<f32>(0.025); }
        case 1u: {
            // Bare matte lacquer, and printed film over it that keeps a gloss of its own (`coat` is its coverage).
            roughness = mix(clamp(roughness, 0.46, 0.60), 0.36, coat);
            f0 = vec3<f32>(0.045 * (1.0 - coat));
        }
        default: {}
    }
    var ray = reflect(-v, n);
    if material.lighting.x < 0.5 { ray = probe_direction(world, ray, roughness); }
    var env = layer_environment(ray, roughness, sharp);
    if roughness < 0.3 { env = mirrored_light(env); } else { env = open_light(env); }
    let mirrored = layer_reflectance(f0, nv, roughness);
    let lost = max(mirrored.r, max(mirrored.g, mirrored.b));
    let highlight = visibility * sun_share * sun_lobe(n, v, sun, roughness, f0);
    var color = body * (1.0 - lost) + occlusion * (env * mirrored * intensity + highlight * sparkle);
    if coat > 0.0 {
        // The clear coat mirrors the surroundings sharply over the colour, and dims what passes it on the way in
        // and out; a pale paint sends most of the second loss back up again.
        let f = layer_reflectance(vec3<f32>(0.045), nv, coat_roughness) * coat;
        let coat_env = mirrored_light(layer_environment(coat_ray, coat_roughness, sharp));
        let coat_sun = visibility * coat * sun_lobe(n, v, sun, sun_roughness, vec3<f32>(0.045));
        color = color * (vec3<f32>(1.0) - f) * (vec3<f32>(1.0) - f * (vec3<f32>(1.0) - pigment)) + occlusion * (coat_env * f * intensity + coat_sun);
    }
    return vec4<f32>(paint_encoded(color), opacity);
}

fn car_layers(n: vec3<f32>, base_nv: f32, v: vec3<f32>, sun: vec3<f32>, base: vec3<f32>,
    albedo: vec3<f32>, opacity: f32, visibility: f32, occlusion: f32, open: f32,
    local: vec3<f32>, sharp: vec3<f32>, world: vec3<f32>, coat_ray: vec3<f32>, coat_width: f32, surface: vec4<f32>) -> vec4<f32> {
    if layered_paint_on() {
        return paint_layers(n, base_nv, v, sun, base, albedo, opacity, visibility, occlusion, open, local, sharp, world, coat_ray, coat_width, surface);
    }
    return layered_material(n, base_nv, v, sun, base, albedo, opacity, visibility, occlusion, open, local, sharp, world, coat_ray, coat_width, surface);
}
