// Light followed from surface to surface, up to `bounce.path.x` of them.
// `bounce.path.w`: 1 the light cache may be read, 2 it may be written.
const MOST_SURFACES = 3u;
const CACHE_PROBES = 8u;
const NO_CELL = 0xffffffffu;
// Samples before a cell's light is taken.
const SETTLED = 12.0;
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

// Half a metre near the camera, twice that with each doubling of the distance.
fn cell_size(point: vec3<f32>) -> f32 {
    return 0.5 * exp2(floor(log2(1.0 + distance(point, bounce.camera.xyz) / 24.0)));
}

// The cell of a surface point that faces `normal`, or NO_CELL. `claim` takes a free one for a place without any.
fn light_cell(point: vec3<f32>, normal: vec3<f32>, size: f32, claim: bool) -> u32 {
    let along = abs(normal);
    var side = vec2<f32>(0.0, normal.x);
    if along.y > along.x { side = vec2<f32>(1.0, normal.y); }
    if along.z > max(along.x, along.y) { side = vec2<f32>(2.0, normal.z); }
    let facing = u32(side.x) * 2u + u32(side.y < 0.0);
    // The quarter keeps level ground at a whole height off the border of two cells.
    let place = bitcast<vec3<u32>>(vec3<i32>(floor(point / size + 0.25)));
    let mixed = hash(place + vec3<u32>(facing * 0x1f123bb5u, bitcast<u32>(size), facing));
    let key = max(mixed.y, 1u);
    let last = arrayLength(&light_cells) - 1u;
    for (var i = 0u; i < CACHE_PROBES; i++) {
        let at = (mixed.x + i) & last;
        if atomicLoad(&light_cells[at].key) == key { return at; }
    }
    if !claim { return NO_CELL; }
    for (var i = 0u; i < CACHE_PROBES; i++) {
        let at = (mixed.x + i) & last;
        let taken = atomicCompareExchangeWeak(&light_cells[at].key, 0u, key);
        if taken.exchanged || taken.old_value == key { return at; }
    }
    return NO_CELL;
}

fn bring(at: u32, light: vec3<f32>) {
    let steps = vec3<u32>(light * LIGHT_STEPS + 0.5);
    atomicAdd(&light_cells[at].red, steps.r);
    atomicAdd(&light_cells[at].green, steps.g);
    atomicAdd(&light_cells[at].blue, steps.b);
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
        // Cars move, so the light on them belongs to no place. Their paint is all that is glossy.
        if reads && hit.family < 4u {
            let size = cell_size(hit.point);
            let at = light_cell(hit.point, hit.normal, size, writes);
            if at != NO_CELL {
                let kept = light_cells[at].settled;
                let last = unpack2x16float(kept.y);
                // A cell as near as its own size may reach round the corner.
                if last.y >= SETTLED && hit.distance > 1.5 * size && !(feeds && k == 0u) {
                    arrives[k] = vec3<f32>(unpack2x16float(kept.x), last.x);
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
        let light = min(arrives[k] + beyond, vec3<f32>(LIGHT_MOST));
        if cells[k] != NO_CELL && (known || i < surfaces) { bring(cells[k], light); }
        beyond = emitted[k] + reflected[k] * light;
    }
    return beyond;
}
