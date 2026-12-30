// Where water lies on the ground, for `normal.wgsl`: lane drainage on roads, patches on paving, the film on scenery and
// the roofs over roads.

// `wet_tuning.x` is 2 for drainage, plus 1 where water gathers unevenly on roads (`wet_road_detail`) and 2 for small
// puddles and lamp streaks on sidewalks (`wet_sidewalk_detail`).
fn wet_detail() -> bool { return fract(light.wet_tuning.x * 0.5) > 0.25; }
fn wet_slabs() -> bool { return light.wet_tuning.x > 3.5; }

// Position stays in world space. Only the cross-section comes from mesh UVs, so
// the low spots bend with a lane without repeating along its 40 metre texture.
fn drainage_pool(in:Output, field:f32, threshold:f32)->f32 {
    let dx = dpdx(in.world);
    let dy = dpdy(in.world);
    let place = road_place(in.uv,dx,dy,dpdx(in.uv),dpdy(in.uv),vec3(0.0),vec3(0.0));
    let world = in.world.xy;
    let lane = place.lane * (1.0-place.crossing) * place.sharp;
    let sway = (road_noise(world,2.4,32.0)-0.5)*0.07;
    let u = place.u;
    let track = min(abs(u-0.27-sway),abs(u-0.73-sway));
    let rut = 1.0-smoothstep(0.025,0.12,track);
    let edge = 1.0-smoothstep(0.025,0.14,min(u,1.0-u));
    let verge = edge * (1.0-0.72*road_paint);
    let trough = max(rut,verge);
    var basin = 0.74+0.38*road_noise(world,3.8,31.0);
    var section = lane*(0.205*trough*basin-0.102);
    if wet_detail() {
        // Some stretches of a street are worn deep and hold long pools in the wheel paths and the gutter. Others are sound,
        // and their crown sheds nearly all of the water.
        let worn = smoothstep(0.30,0.72,road_noise(world,19.0,35.0));
        basin *= mix(0.55,1.55,worn);
        section = lane*(0.27*max(rut,1.15*verge)*basin-0.135);
    }
    let grain = (road_noise(world,0.43,33.0)-0.5)*road_octave(place.footprint,0.43);
    let flecks = (road_noise(world,0.115,34.0)-0.5)*road_octave(place.footprint,0.115);
    let depth = field-threshold+section+0.104*grain+0.044*flecks-0.016;
    // A drying pool ends in damp asphalt rather than at a bank.
    let width = clamp(0.016+0.29*place.footprint,0.016,0.15)+0.075*road_drying();
    let bank = smoothstep(-width,width,depth);
    let fill = smoothstep(0.0,0.115+0.14*road_drying(),depth);
    // The thin margin breaks highlights up, deeper pools retain a clean reflection.
    return bank*(0.54+0.46*fill)*smoothstep(0.0,0.76,light.water.y);
}
// Sidewalks, plazas and lots: evenly damp slabs with a dull film that follows the picture, and here and there a shallow
// puddle in a worn spot. `colour` is the authored picture, whose dark lines are the cracks and joints.
var<private> paving_film: f32;
fn on_paving() -> bool { return light.wet_tuning.x > 1.5 && uv_offset.material.y <= 0.5; }
fn paving_pool(world: vec2<f32>, footprint: f32, relief: f32, colour: vec3<f32>) -> f32 {
    let low = road_noise(world, max(light.wet_tuning.z * 0.45, 0.25), 51.0);
    let drying = road_drying();
    // Leaves and grass on the ground are no slab: they shed the water and keep their colour.
    let bright = max(colour.r, max(colour.g, colour.b));
    let litter = smoothstep(0.08, 0.20, (bright - min(colour.r, min(colour.g, colour.b))) / max(bright, 0.05));
    let luma = road_luma(colour);
    paving_film = mix(0.30, 0.70, smoothstep(0.12, 0.45, luma)) * mix(1.0, smoothstep(0.30, 0.65, low), drying) * (1.0 - litter);
    if light.wet_tuning.y < 0.0 { return 0.0; }
    let grain = (road_noise(world, 0.30, 52.0) - 0.5) * road_octave(footprint, 0.30);
    let crack = 1.0 - smoothstep(0.08, 0.24, luma);
    // Fewer than on the road, and without a bank: the water thins out into the damp slab.
    var spot = low - 0.17;
    if wet_slabs() {
        // Some stretches have sunk: a few small puddles lie close together there, and the slabs beyond have none.
        let sunk = smoothstep(0.42, 0.75, road_noise(world, 7.0, 53.0));
        spot = max(spot, 0.6 * road_noise(world, 1.1, 54.0) + 0.35 * sunk - 0.17);
    }
    let depth = spot - light.wet_tuning.y + relief + 0.22 * grain + 0.12 * crack - 0.10 * drying;
    return 0.8 * smoothstep(0.0, 0.20 + min(footprint, 0.1), depth) * (1.0 - litter) * smoothstep(0.0, 0.76, light.water.y);
}

// The rain on scenery beside the road (`rain_film.wgsl`). Roads keep `wet_surface` alone. Sidewalks and plazas have it
// too, but soak up more of the water than asphalt.
fn scenery_film(in: Output, n: vec3<f32>, opaque: bool) -> RainFilm {
    var film = NO_FILM;
    if !opaque || uv_offset.material.y > 0.5 || !rain_falls(globals.fog_range.w) { return film; }
    let plane = unit(in.normal);
    film = rain_film(in.world, plane, in.tangent*n.x+in.binormal*n.y+in.normal*n.z, rain_kind(uv_offset.material.w));
    if uv_offset.value.z > 0.5 {
        let level = smoothstep(0.82,0.90,plane.z);
        film.wet *= 1.0-0.65*level;
        film.gloss *= 1.0-level;
    }
    return film;
}
// Water fills part of the relief of the normal map.
fn film_normal(in: Output, bumpy: vec3<f32>) -> vec3<f32> { return mix(bumpy, unit(in.normal), 0.4); }

// How much of the weather reaches the road: 1 in the open, 0 well inside a tunnel (`RenderBackend::set_sheltered_roads`).
// `light.shelter` is how many pieces there are and the circle that holds them; each piece is its two ends with how far in
// from the open they are, then its half width and height.
var<private> rain_reach: f32;
fn rain_exposure(world: vec3<f32>) -> f32 {
    if light.shelter.x < 0.5 || light.water.x <= 0.0 { return 1.0; }
    if distance(world.xy, light.shelter.yz) > light.shelter.w { return 1.0; }
    var depth = 0.0;
    for (var i = 0u; i < u32(light.shelter.x); i++) {
        let a = light.roofed[3u * i];
        let b = light.roofed[3u * i + 1u];
        let half = light.roofed[3u * i + 2u].xy;
        let along = b.xyz - a.xyz;
        let t = clamp(dot(world.xy - a.xy, along.xy) / max(dot(along.xy, along.xy), 1e-3), 0.0, 1.0);
        let off = world - (a.xyz + along * t);
        // A street over the tunnel is out in the rain.
        if abs(off.z) > half.y { continue; }
        depth = max(depth, mix(a.w, b.w, t) * (1.0 - smoothstep(half.x - 1.0, half.x + 1.0, length(off.xy))));
    }
    // Cars carry water in and wind blows it: the wet ends raggedly, some car lengths past the mouth.
    let ragged = depth + 14.0 * (wet_noise(world.xy * 0.22) + 0.35 * wet_noise(world.xy * 1.3) - 0.65);
    return 1.0 - smoothstep(6.0, 30.0, ragged) * smoothstep(0.0, 8.0, depth);
}
