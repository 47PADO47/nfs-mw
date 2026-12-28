// Fog that lies on the ground (`Globals::air`: x = its base in metres, y = how fast it thins above that, per metre,
// z = how far one sees in it, w = its glow towards the sun, or below zero how
// much darker it is overhead than at the horizon, at night). Shared by every surface, the sky and the light in the fog.

// The share of the fog that is left high up.
const FOG_ALOFT = 0.5;

fn fog_below(height: f32) -> f32 {
    let above = height - globals.air.x;
    if above <= 0.0 { return above; }
    return (1.0 - exp(-above * globals.air.y)) / globals.air.y;
}
// The metres of full fog between the camera and `world`. What is near stays clearer than in even fog of the same depth,
// and what is far goes sooner: a road one can drive on, without a view.
fn fog_path(world: vec3<f32>) -> f32 {
    let far = distance(world, globals.camera_pos.xyz);
    let fog = clamp(globals.scatter_rayleigh.w - 1.0, 0.0, 1.0);
    if fog <= 0.0 || globals.air.z <= 0.0 { return far; }
    var thick = 1.0;
    if globals.air.y > 0.0 {
        let rise = world.z - globals.camera_pos.z;
        if abs(rise) > 0.5 { thick = (fog_below(world.z) - fog_below(globals.camera_pos.z)) / rise; }
        else { thick = exp(-max(world.z - globals.air.x, 0.0) * globals.air.y); }
    }
    // The thin mist of heavy rain has no banks.
    let path = far * mix(1.0, mix(FOG_ALOFT, 1.0, thick), smoothstep(0.2, 0.6, fog));
    return path * pow(max(path / globals.air.z, 1e-4), 0.5 * fog);
}
// How much brighter the fog is where one looks towards the sun. At night the light comes from the city, so it is darker up
// in the sky.
fn fog_glow(ray: vec3<f32>) -> vec3<f32> {
    if globals.air.w < 0.0 {
        return vec3(1.0) + globals.air.w * smoothstep(0.0, 0.6, ray.z) * vec3(1.08, 1.0, 0.86);
    }
    let towards = max(dot(ray, globals.to_sun.xyz), 0.0);
    let soft = towards * towards * towards;
    return vec3(1.0) + globals.air.w * soft * (0.35 + 0.65 * soft * soft) * vec3(1.0, 0.86, 0.62);
}
// Weather fog takes the place of the authored scattering, whose rules differ per material family: `rgb` fades into one
// grey. `share` is how much of the grey the surface itself brings; added and subtracted light only fades.
fn weather_fogged(rgb: vec3<f32>, world: vec3<f32>, share: f32, night: f32) -> vec3<f32> {
    let fog = globals.scatter_rayleigh.w - 1.0;
    if fog <= 0.0 { return rgb; }
    let sum = globals.scatter_rayleigh.xyz + globals.scatter_mie.xyz;
    let left = exp(-sum * fog_path(world) * globals.to_sun.w);
    let grey = globals.fog_color.rgb * mix(vec3(1.0), vec3(0.30, 0.35, 0.45), night);
    let glow = fog_glow(normalize(world - globals.camera_pos.xyz));
    return mix(rgb, grey * glow * share, fog * (vec3(1.0) - left));
}
