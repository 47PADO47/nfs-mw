// Road variation (F8): docs/specs/road-surface-detail.md, "Road variation". Appended after `road_surface.wgsl`, which
// calls it only while the option is on. World-anchored, low-frequency changes so that strips sharing one diffuse, and
// the 40 m repeat of each strip, stop looking alike. Every brightness term is zero-mean in linear light by construction:
// a field about its mean scales linear light by 1 + x through `road_linear`, as the colour is display-encoded.

// Oil coverage of the pixel being shaded, for the thin-film sheen of `wet_surface`.
var<private> road_oil: f32;
// `light.variation.z` bits: wheel paths, paint wear and dirt, oil, tar and rubber.
const ROAD_WHEEL_PATHS: u32 = 1u;
const ROAD_PAINT_WEAR: u32 = 2u;
const ROAD_STAINS: u32 = 4u;
const ROAD_LEAVES: u32 = 8u;
// Means over the plane, so the darkening fields can be centred: smoothstep(0.6, 0.8, value noise) (grime),
// smoothstep(0.55, 0.75, value noise) (oil drips), and the share of a lane its centre band covers.
const ROAD_GRIME_MEAN: f32 = 0.203;
const ROAD_DRIP_MEAN: f32 = 0.26;
const ROAD_CENTRE_MEAN: f32 = 0.20;
// The wheel-path bands cover 0.24 of a lane and the centre band 0.20: path - 1.2 centre averages zero across it.
const ROAD_CENTRE_BALANCE: f32 = 1.2;

// Where on the road a pixel is, from the UV Jacobian and the turn of the tangent.
struct RoadPlace {
    // Across the strip, 0 to 1.
    u: f32,
    // 1 on strips whose u spans one 4 m lane edge to edge.
    lane: f32,
    // 1 on lane strips shorter along v than the 40 m of a lane (crosswalk and stop-line strips).
    crossing: f32,
    // 1 on the wide intersection strips (about 10 m per u).
    junction: f32,
    // 1 while a pixel covers little of the lane's width, so thin bands do not alias.
    sharp: f32,
    // How fast the road turns, in radians per metre.
    curve: f32,
    // The larger side of the pixel on the road, in metres.
    footprint: f32,
    // Metres per unit of u and of v (0 where the UV does not map).
    per_u: f32,
    per_v: f32,
    // The pixel's texture coordinate.
    uv: vec2<f32>,
};

fn road_place(uv: vec2<f32>, dx: vec3<f32>, dy: vec3<f32>, ux: vec2<f32>, uy: vec2<f32>, tx: vec3<f32>,
    ty: vec3<f32>) -> RoadPlace {
    var place = RoadPlace(fract(uv.x), 0.0, 0.0, 0.0, 0.0, 0.0, max(length(dx), length(dy)), 0.0, 0.0, uv);
    place.sharp = 1.0 - smoothstep(0.02, 0.08, max(abs(ux.x), abs(uy.x)));
    place.curve = max(length(tx), length(ty)) / max(place.footprint, 1e-4);
    let det = ux.x * uy.y - ux.y * uy.x;
    if abs(det) < 1e-14 { return place; }
    let per_u = length((dx * uy.y - dy * ux.y) / det);
    let per_v = length((dy * ux.x - dx * uy.x) / det);
    place.per_u = per_u;
    place.per_v = per_v;
    if uv_offset.road.x > 0.5 {
        // The other looks: lanes of 3.5 to 6 m, crossings that repeat every 8 to 10 m, junction squares of 10 and 20 m.
        place.lane = smoothstep(3.0, 3.4, per_u) * (1.0 - smoothstep(6.0, 7.0, per_u));
        place.crossing = place.lane * (1.0 - smoothstep(12.0, 20.0, per_v));
        place.junction = smoothstep(7.5, 9.0, min(per_u, per_v)) * (1.0 - smoothstep(24.0, 30.0, max(per_u, per_v)));
        return place;
    }
    place.lane = 1.0 - smoothstep(0.3, 0.6, abs(per_u - 4.0));
    place.crossing = place.lane * smoothstep(4.0, 8.0, abs(per_v - 40.0));
    place.junction = 1.0 - smoothstep(1.0, 2.0, abs(per_u - 10.0));
    return place;
}

// Value noise in [0, 1) at `size` metres; `seed` keeps the fields apart.
fn road_noise(p: vec2<f32>, size: f32, seed: f32) -> f32 {
    return wet_noise(p / size + vec2(seed * 17.31, seed * 41.73));
}
// An octave of `size` metres, gone before a pixel covers a quarter of it (no shimmer far away).
fn road_octave(footprint: f32, size: f32) -> f32 {
    return 1.0 - smoothstep(0.1 * size, 0.25 * size, footprint);
}
// The factor on a display-encoded colour that scales its linear light by 1 + x.
fn road_linear(x: f32) -> f32 {
    return pow(max(1.0 + x, 0.0), 1.0 / 2.2);
}
fn road_luma(c: vec3<f32>) -> f32 {
    return dot(c, vec3(0.2126, 0.7152, 0.0722));
}

// Changes `tex` and `spec` in place; returns the roughness offset and the asphalt-detail strength factor. `tilt` is the
// authored tangent-space normal's xy (cracks). Takes no derivatives.
fn road_variation(world: vec2<f32>, place: RoadPlace, mask: f32, tilt: vec2<f32>, relief: Parallax,
    tex: ptr<function, vec4<f32>>, spec: ptr<function, vec4<f32>>) -> vec2<f32> {
    let s = light.variation.x;
    let l = 1.0 / light.variation.y;
    let flags = u32(light.variation.z + 0.5);
    let footprint = place.footprint;
    let asphalt = 1.0 - mask;
    let authored = (*tex).rgb;
    // Tone: octaves of l, l/3 and l/9 metres about their mean, the largest weakest so a single view keeps its average.
    let tone = 0.2 * (road_noise(world, l, 0.0) - 0.5) + 0.35 * (road_noise(world, l / 3.0, 1.0) - 0.5)
        + 0.25 * (road_noise(world, l / 9.0, 2.0) - 0.5) * road_octave(footprint, l / 9.0);
    let warm = road_noise(world, 0.7 * l, 3.0) - 0.5;
    let grime_field = smoothstep(0.6, 0.8, road_noise(world, l / 4.0, 4.0));
    let grime = (grime_field - ROAD_GRIME_MEAN) * road_octave(footprint, l / 4.0);
    // Weights chosen so that a single view, which sees only a few of the largest patches, keeps its average within about
    // 2 % (docs/specs/road-surface-detail.md).
    let patchy = s * road_look.wear.x;
    var x = patchy * asphalt * (0.4 * tone - 0.2 * grime);
    let gloss = road_noise(world, l / 3.0, 8.0) - 0.5;
    // The specular map scales the sun's highlight, which can dominate a sunlit view: kept mild for the same reason.
    var rough = patchy * asphalt * (0.08 * gloss + 0.05 * grime);
    var shine = 1.0 - patchy * asphalt * (0.5 * gloss + 0.3 * grime);
    // The lane's cross-section: polished wheel paths at about a quarter and three quarters across, the centre between.
    let path = 1.0 - smoothstep(0.03, 0.09, min(abs(place.u - 0.27), abs(place.u - 0.73)));
    let centre = 1.0 - smoothstep(0.06, 0.14, abs(place.u - 0.5));
    let along = road_noise(world, 0.5 * l, 5.0);
    let lane = place.lane * place.sharp;
    if (flags & ROAD_WHEEL_PATHS) != 0u {
        let wear = s * road_look.wear.y * lane * asphalt * (0.4 + 0.6 * along);
        x += 0.05 * wear * (path - ROAD_CENTRE_BALANCE * centre);
        rough -= 0.08 * wear * path;
    }
    road_oil = 0.0;
    if (flags & ROAD_STAINS) != 0u {
        let dirty = s * road_look.wear.w;
        // Oil drips down the lane centre, darker and smoother; centred over the lane so the road keeps its mean.
        // These purely arithmetic noise fields are visible only inside their road markings.
        // Keep the mean correction outside the gate even when the octave has faded away.
        let octave = road_octave(footprint, 1.5);
        var oil = 0.0;
        if lane * asphalt * centre * octave > 0.0 {
            let drips = smoothstep(0.55, 0.75, road_noise(world, 1.5, 12.0)) * octave;
            oil = lane * asphalt * centre * drips * (0.5 + 0.5 * road_noise(world, 20.0, 13.0));
        }
        x -= 0.3 * dirty * (oil - lane * asphalt * ROAD_CENTRE_MEAN * ROAD_DRIP_MEAN * 0.75);
        rough -= 0.12 * dirty * oil;
        road_oil = oil * dirty;
        // Tyre rubber and drips where cars wait and turn: crosswalk and stop-line strips and intersections.
        let waiting = max(place.crossing * (path + centre), place.junction);
        if waiting * asphalt > 0.0 {
            let rubber = waiting * asphalt * smoothstep(0.45, 0.75, road_noise(world, 3.0, 14.0));
            x -= 0.25 * dirty * rubber;
        }
        // Skid marks: two tyre tracks 1.6 m apart in some 12 m cells, more of them on curves.
        let cell = vec2<i32>(floor(world / 12.0));
        let odds = 0.06 + 0.3 * smoothstep(0.005, 0.03, place.curve);
        let offset = 0.15 + 0.3 * wet_hash(cell + vec2(5, 9));
        let tracks = 1.0 - smoothstep(0.02, 0.05, min(abs(place.u - offset), abs(place.u - offset - 0.4)));
        let streak = step(wet_hash(cell), odds * road_look.more.x) * lane * asphalt * tracks;
        if streak > 0.0 {
            let skid = streak * smoothstep(0.3, 0.7, road_noise(world, 4.0, 15.0));
            x -= 0.3 * s * skid;
            rough -= 0.06 * s * skid;
        }
        // Tar-sealed cracks and fresh patches: the darkest asphalt is glossier (sealant and new binder).
        let tar = asphalt * smoothstep(0.13, 0.07, road_luma(authored));
        rough -= 0.15 * dirty * tar;
        shine *= 1.0 + 0.6 * dirty * tar;
    }
    var colour = authored * road_linear(x);
    colour *= vec3(road_linear(0.1 * patchy * asphalt * warm), 1.0, road_linear(-0.1 * patchy * asphalt * warm));
    if (flags & ROAD_PAINT_WEAR) != 0u {
        let v = road_paint_variation(world, place, mask, colour, tilt, relief, footprint, path, along);
        colour = v.rgb;
        rough += v.a;
    }
    // Leaves lie on top of everything, paint included.
    if (flags & ROAD_LEAVES) != 0u {
        rough += road_leaves(world, place, path, centre, &colour);
    }
    *tex = vec4(colour, (*tex).a);
    *spec = vec4((*spec).rgb * clamp(shine, 0.3, 1.7), (*spec).a);
    return vec2(rough, clamp(1.0 + 1.2 * s * (road_noise(world, l / 5.0, 9.0) - 0.5), 0.3, 1.7));
}

// Paint wear, dirt and ghost lines. Returns the colour and the roughness offset.
fn road_paint_variation(world: vec2<f32>, place: RoadPlace, mask: f32, colour: vec3<f32>, tilt: vec2<f32>,
    relief: Parallax, footprint: f32, path: f32, along: f32) -> vec4<f32> {
    let s = light.variation.x * road_look.wear.z;
    let l = 1.0 / light.variation.y;
    var out = colour;
    var rough = 0.0;
    let edge = 1.0 - smoothstep(0.0, 0.25, min(place.u, 1.0 - place.u));
    if mask > 0.0 {
        let fade = 2.0 * (road_noise(world, l / 6.0, 6.0) - 0.5);
        let spots = mix(1.0, smoothstep(0.45, 0.7, road_noise(world, 0.35, 7.0)), road_octave(footprint, 0.35));
        // Worn where the stretch has faded, where tyres roll over it (bars and stripes across a lane's wheel paths) and,
        // a little, where cars cross the lines near the strip's edges.
        let tyres = 0.8 * path * place.lane * place.sharp * (0.5 + 0.5 * along);
        let crossed = 0.4 * (1.0 - smoothstep(0.08, 0.15, min(place.u, 1.0 - place.u)))
            * smoothstep(0.6, 0.8, road_noise(world, 6.0, 16.0));
        let worn = max(clamp(fade, 0.0, 1.0), max(tyres, crossed)) * mix(0.35, 1.0, spots);
        let crisp = clamp(-fade, 0.0, 1.0);
        let under = vec3(road_luma(colour) * 0.36);
        var painted = mix(colour * (1.0 + 0.08 * s * crisp), under, clamp(0.6 * s * worn, 0.0, 0.9));
        // Grime spreads over the paint, most towards the strip's edges (gutter), least on the crown.
        let dirt = 0.6 * edge + 0.4 * smoothstep(0.6, 0.8, road_noise(world, l / 4.0, 4.0));
        painted = mix(painted, painted * vec3(0.78, 0.74, 0.68), clamp(0.45 * s * dirt, 0.0, 0.6));
        // The asphalt's cracks show through: where the authored normal tilts sharply, the paint darkens.
        let crack = smoothstep(0.15, 0.4, length(tilt));
        painted *= 1.0 - 0.45 * clamp(s, 0.0, 1.0) * crack;
        out = mix(colour, painted, mask);
        rough += 0.06 * s * mask * worn;
    }
    // Ghost lines: an older marking a little to the side, in some stretches, faint.
    let stretch = smoothstep(0.68, 0.8, road_noise(world, 15.0, 17.0)) * place.lane;
    if uv_offset.material.y > 1.5 && stretch > 0.0 && mask < 1.0 {
        let side = select(-0.05, 0.05, road_noise(world, 30.0, 18.0) > 0.5);
        let old = textureSampleGrad(diffuse_texture, material_sampler, relief.uv + vec2(side, 0.0), relief.gx, relief.gy);
        var old_mask = road_paint_mask(old.rgb);
        if uv_offset.material.y > 2.5 { old_mask = old.a; }
        let ghost = 0.15 * clamp(s, 0.0, 1.5) * stretch * old_mask * (1.0 - mask);
        out = mix(out, mix(out, old.rgb, 0.6), ghost);
    }
    return vec4(out, rough);
}

// Thin-film interference of an oil film (refractive index 1.47, 300-800 nm thick) on water, per channel in [0, 1]:
// the optical path 2 n d cos(theta_t) in wavelengths of red, green and blue light.
fn road_thin_film(nv: f32, world: vec2<f32>) -> vec3<f32> {
    let thickness = 300.0 + 500.0 * road_noise(world, 0.6, 11.0);
    let cos_t = sqrt(max(1.0 - (1.0 - nv * nv) / (1.47 * 1.47), 0.0));
    let phase = 2.0 * 1.47 * thickness * cos_t / vec3(650.0, 532.0, 450.0);
    return 0.5 + 0.5 * cos(6.2831853 * phase);
}
