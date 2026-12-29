// Light followed from surface to surface, up to `bounce.path.x` of them.
// `bounce.path.w`: 1 the light cache may be read, 2 it may be written.
const MOST_SURFACES = 3u;
// Of so many paths one passes the cell at its first surface by and brings it new light.
const FEEDERS = 4u;

// Spread by the cosine, which cancels the cosine and pi of a diffuse surface.
fn scatter_diffuse(n: vec3<f32>, u: vec2<f32>) -> vec3<f32> {
    let axis = select(vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(1.0, 0.0, 0.0), abs(n.z) > 0.9);
    let x = normalize(cross(axis, n));
    let angle = u.y * 6.28318531;
    let disk = x * cos(angle) + cross(n, x) * sin(angle);
    return disk * sqrt(u.x) + n * sqrt(1.0 - u.x);
}

// The cell of a surface point that faces `normal`, or NO_CELL. `claim` takes a free one for a place without any.
fn light_cell(point: vec3<f32>, normal: vec3<f32>, size: f32, claim: bool) -> u32 {
    let addr = cell_address(point, normal, size);
    let last = arrayLength(&light_cells) - 1u;
    for (var i = 0u; i < CACHE_PROBES; i++) {
        let at = (addr.x + i) & last;
        if atomicLoad(&light_cells[at].key) == addr.y { return at; }
    }
    if !claim { return NO_CELL; }
    for (var i = 0u; i < CACHE_PROBES; i++) {
        let at = (addr.x + i) & last;
        let taken = atomicCompareExchangeWeak(&light_cells[at].key, 0u, addr.y);
        if taken.exchanged || taken.old_value == addr.y { return at; }
    }
    return NO_CELL;
}

fn bring(at: u32, light: vec3<f32>, indirect: vec3<f32>) {
    let steps = vec3<u32>(light * LIGHT_STEPS + 0.5);
    let isteps = vec3<u32>(indirect * LIGHT_STEPS + 0.5);
    atomicAdd(&light_cells[at].red, steps.r);
    atomicAdd(&light_cells[at].green, steps.g);
    atomicAdd(&light_cells[at].blue, steps.b);
    atomicAdd(&light_cells[at].indirect_red, isteps.r);
    atomicAdd(&light_cells[at].indirect_green, isteps.g);
    atomicAdd(&light_cells[at].indirect_blue, isteps.b);
    atomicAdd(&light_cells[at].samples, 1u);
}

// How far the first segment of the last path went.
var<private> first_length: f32;

fn path_light(start: vec3<f32>, direction: vec3<f32>, seed: vec3<u32>) -> vec3<f32> {
    let reads = (bounce.path.w & 1u) != 0u;
    let writes = (bounce.path.w & 2u) != 0u;
    let feeds = writes && hash(seed).z % FEEDERS == 0u;
    var emitted: array<vec3<f32>, MOST_SURFACES>;
    var reflected: array<vec3<f32>, MOST_SURFACES>;
    var arrives: array<vec3<f32>, MOST_SURFACES>;
    var cells: array<u32, MOST_SURFACES>;
    var origin = start;
    var ray = direction;
    var surfaces = 0u;
    // What comes from beyond the last surface, and whether that is known.
    var beyond = vec3<f32>(0.0);
    var known = false;
    for (var k = 0u; k < min(bounce.path.x, MOST_SURFACES); k++) {
        let hit = find(origin, ray);
        if k == 0u { first_length = ray_length; }
        if hit.ends {
            beyond = hit.light;
            known = true;
            break;
        }
        emitted[k] = path_emission(hit);
        reflected[k] = path_reflectance(hit);
        cells[k] = NO_CELL;
        surfaces = k + 1u;
        // Cars move, so the light on them belongs to no place. Their paint is all that is glossy (family >= 5).
        if reads && hit.family < 5u {
            let size = cell_size(hit.point, bounce.camera.xyz);
            let at = light_cell(hit.point, hit.normal, size, writes);
            if at != NO_CELL {
                let last = unpack2x16float(light_cells[at].settled_bc);
                // A cell as near as its own size may reach round the corner.
                if last.y >= SETTLED && hit.distance > 1.5 * size && !(feeds && k == 0u) {
                    arrives[k] = vec3<f32>(unpack2x16float(light_cells[at].settled_rg), last.x);
                    known = true;
                    break;
                }
                if writes { cells[k] = at; }
            }
        }
        arrives[k] = path_direct(hit);
        let bits = hash(seed + vec3<u32>(0u, 0u, (k + 1u) * 0x9e3779b9u));
        ray = scatter_diffuse(hit.normal, vec2<f32>(bits.xy >> vec2<u32>(8u)) / 16777216.0);
        origin = hit.point;
    }
    // Back to the start. The light at the last surface of a path that was cut short is no sample: some of it is missing.
    for (var i = surfaces; i > 0u; i--) {
        let k = i - 1u;
        let indirect = min(beyond, vec3<f32>(LIGHT_MOST));
        let light = min(arrives[k] + beyond, vec3<f32>(LIGHT_MOST));
        if cells[k] != NO_CELL && (known || i < surfaces) { bring(cells[k], light, indirect); }
        beyond = emitted[k] + reflected[k] * light;
    }
    return beyond;
}
