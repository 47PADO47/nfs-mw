// The three maps of a normal-mapped material, read together: plain, through the older texture variation, or varied in
// place (`surface_layers.wgsl`). Appended after `normal.wgsl`, which marches the relief at `relief_shift` first.
struct MaterialTexels { colour: vec4<f32>, normal: vec4<f32>, specular: vec4<f32> };
var<private> material_shift: TileShift;
var<private> material_hex: HexTile;

// Where the picture is read at this pixel: decides `relief_shift` before the relief is marched.
fn place_material(uv: vec2<f32>, world: vec3<f32>) {
    let code = uv_offset.material.z;
    relief_shift = vec2(0.0);
    let size = vec2<f32>(textureDimensions(diffuse_texture));
    if tile_varies(code) && tile_shifts(code) {
        material_shift = tile_shift(uv, size, world, code);
        relief_shift = select(material_shift.a, material_shift.b, material_shift.blend > 0.5);
        return;
    }
    if layer_varies(code, uv_offset.material.w) && layer_hexes(code) {
        material_hex = hex_tile(uv, size, code);
        relief_shift = hex_strongest(material_hex);
    }
}

fn material_at(uv: vec2<f32>, relief: Parallax) -> MaterialTexels {
    return MaterialTexels(textureSampleGrad(diffuse_texture, material_sampler, uv, relief.gx, relief.gy),
        textureSampleGrad(normal_texture, material_sampler, uv, relief.gx, relief.gy),
        textureSampleGrad(specular_texture, material_sampler, uv, relief.gx, relief.gy));
}

fn read_material(uv: vec2<f32>, world: vec3<f32>, relief: Parallax) -> MaterialTexels {
    let code = uv_offset.material.z;
    let layers = uv_offset.material.w;
    let older = tile_varies(code);
    let placed = layer_varies(code, layers);
    var m: MaterialTexels;
    if older && tile_shifts(code) {
        let a = material_at(relief.uv + material_shift.a, relief);
        let b = material_at(relief.uv + material_shift.b, relief);
        let w = tile_blend(material_shift, a.colour.rgb, b.colour.rgb);
        m = MaterialTexels(mix(a.colour, b.colour, w), mix(a.normal, b.normal, w), mix(a.specular, b.specular, w));
    } else if placed && layer_hexes(code) {
        let a = material_at(relief.uv + material_hex.a, relief);
        let b = material_at(relief.uv + material_hex.b, relief);
        let c = material_at(relief.uv + material_hex.c, relief);
        let w = hex_weights(material_hex, a.colour.rgb, b.colour.rgb, c.colour.rgb);
        m = MaterialTexels(a.colour * w.x + b.colour * w.y + c.colour * w.z, a.normal * w.x + b.normal * w.y + c.normal * w.z,
            a.specular * w.x + b.specular * w.y + c.specular * w.z);
    } else if light.parallax.x > 0.0 {
        m = material_at(relief.uv, relief);
    } else {
        m = MaterialTexels(textureSampleBias(diffuse_texture, material_sampler, uv, globals.fog_range.z),
            textureSampleBias(normal_texture, material_sampler, uv, globals.fog_range.z),
            textureSampleBias(specular_texture, material_sampler, uv, globals.fog_range.z));
    }
    if !older && !placed { return m; }
    let wx = dpdx(world);
    let wy = dpdy(world);
    let footprint = max(length(wx), length(wy));
    var gain = vec3(1.0);
    if placed {
        gain = map_gain(layers, material_sampler, relief.uv, relief.gx, relief.gy) * layer_wear(world, layer_upright(wx, wy), footprint, code, layers);
    } else {
        gain = tile_tone(world, footprint, code);
        if tile_stains(code) {
            gain *= tile_stain(diffuse_texture, material_sampler, relief.uv, relief.gx, relief.gy, world, code);
        }
    }
    m.colour = vec4(m.colour.rgb * gain, m.colour.a);
    return m;
}

// The decals on the material (main view only: a capture is too coarse for them).
fn material_decals(world: vec3<f32>, colour: vec3<f32>, tangent: vec3<f32>, binormal: vec3<f32>,
    n: ptr<function, vec3<f32>>, spec: ptr<function, vec4<f32>>) -> vec3<f32> {
    if globals.fog_range.w > 0.5 || !takes_decals(uv_offset.material.w) { return colour; }
    decal_slope = vec3(0.0);
    decal_specular = vec2(0.0);
    let painted = surface_decals(material_sampler, world, dpdx(world), dpdy(world),
        globals.camera_pos.xyz, exp2(globals.fog_range.z), colour, true);
    if decal_specular.y > 0.0 {
        let tilt = vec2(dot(decal_slope, unit(tangent)), dot(decal_slope, unit(binormal)));
        *n = unit(*n + vec3(tilt, 0.0));
        *spec = vec4((*spec).rgb * (1.0 - decal_specular.y) + decal_specular.x, (*spec).a);
    }
    return painted;
}
