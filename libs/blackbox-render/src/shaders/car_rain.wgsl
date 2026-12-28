// Water that stands and runs on a car (docs/rain.md): beads of many sizes, drops that run and wipe a track through
// them, threads the wind drives back, and rings where rain lands. Everything is in metres of the car's own space, so
// it sits on the car. `globals.water`: x water on the car, y time, z rain on it now, w how far the wind drove it.

struct CarWater {
    normal: vec3<f32>,
    // Water that bulges here, against a thin film or none.
    cover: f32,
    // Share of the panel under drops too small to draw at this distance.
    fine: f32,
    // How far a drop is from having enough pixels to mirror a lamp by itself.
    coarse: f32,
};

// The largest drop that a panel holds: half of what a centimetre-wide one measures.
const LARGEST_BEAD: f32 = 0.005;

fn water_hash(cell: vec2<i32>, turn: u32) -> vec4<f32> {
    let c = bitcast<vec2<u32>>(cell);
    return flake_samples(vec4<u32>(c.x * FLAKE_AXIS.x + c.y * FLAKE_AXIS.y + turn * FLAKE_AXIS.z) + FLAKE_FACE);
}

// Slope, cover and the unresolved share of drops that hold on to the panel, one to a cell of `size` metres.
// `amount` is how much water there is: every drop starts at its own amount and grows, so none pops up.
fn beads(p: vec2<f32>, size: f32, amount: f32, stretch: f32, footprint: f32, turn: u32) -> vec4<f32> {
    var grid = p / size;
    grid.x += 0.37 * sin(1.7 * grid.y) + 5.0 * fract(floor(grid.y) * 0.618034);
    let own = water_hash(vec2<i32>(floor(grid)), turn);
    let start = 0.5 * own.w + 0.5;
    let grown = sqrt(saturate((amount - start) * 3.5));
    if grown <= 0.0 { return vec4<f32>(0.0); }
    // Many small ones and a few large.
    let big = 0.5 * own.z + 0.5;
    let radius = min(0.13 + 0.31 * big * big, LARGEST_BEAD / size) * grown;
    var d = (fract(grid) - 0.5 - (0.48 - radius) * own.xy) / radius;
    // Drops are not round: each leans its own way, and the wind draws them out.
    d += 0.17 * sin(d.yx * 2.3 + own.zw * 9.0);
    d.x *= stretch;
    let r = length(d);
    let pixel = footprint / (radius * size);
    let resolved = 1.0 - smoothstep(0.8, 2.6, pixel);
    let edge = saturate((1.0 - r) / max(pixel, 0.16) + 0.5) * min(1.0, 1.3 / pixel);
    // A cap is steepest at its rim.
    let unresolved = (1.0 - resolved) * 3.1 * radius * radius;
    return vec4<f32>(-d * (0.75 + 0.65 * r * r) * edge * resolved, edge * resolved, unresolved);
}

struct Track {
    slope: vec2<f32>,
    cover: f32,
    // What it wiped off the beads on its way.
    cleared: f32,
};

// Drops that run along `s`, each in a lane of its own. `t` lies across, `run` is how far they came.
fn tracks(s: f32, t_in: f32, run: f32, lane_width: f32, spacing: f32, girth: f32, amount: f32, footprint: f32,
    turn: u32) -> Track {
    var out = Track(vec2<f32>(0.0), 0.0, 0.0);
    // The path is part of the panel: the next drop follows the same bends.
    let t = t_in + lane_width * (0.30 * sin(s * 19.0 + 3.0 * sin(t_in * 9.0)) + 0.12 * sin(s * 47.0 + t_in * 31.0));
    let lane = floor(t / lane_width);
    let own = water_hash(vec2<i32>(i32(lane), 0), turn);
    // It sticks and slips, at a pace of its own.
    let pace = run * (1.0 + 0.35 * own.x);
    let x = (s - pace - 0.02 * sin(pace * 38.0 + 9.0 * own.z)) / spacing + 7.0 * own.y;
    let drop = water_hash(vec2<i32>(i32(floor(x)), i32(lane)), turn + 1u);
    let grown = saturate((amount - 0.5 * drop.z - 0.5) * 5.0);
    if grown <= 0.0 { return out; }
    let across = (fract(t / lane_width) - 0.5 - 0.2 * drop.y) * lane_width;
    let behind = (0.92 - fract(x)) * spacing;
    let long = (0.5 + 0.35 * drop.x) * spacing;
    let head = girth * (1.0 + 0.35 * drop.w) * grown;
    let age = saturate(behind / long);
    // The head is a drop; the thread behind it thins and breaks into the beads it leaves.
    let shape = vec2<f32>(behind / (head * 1.5), across / head);
    let r = length(shape);
    let pixel = footprint / head;
    let crown = saturate((1.0 - r) / max(pixel, 0.2) + 0.5) * min(1.0, 1.2 / pixel);
    let gaps = sin(s * 190.0 + 20.0 * own.w) + 0.9 * sin(s * 317.0 + 9.0 * drop.w);
    let broken = mix(1.0, smoothstep(-0.2, 0.5, gaps), smoothstep(0.35, 0.8, age));
    let thread = 0.52 * head * sqrt(1.0 - age) + 1e-5;
    let width = max(thread, 0.7 * footprint);
    let lateral = across / width;
    let after = smoothstep(0.0, head, behind) * step(behind, long);
    let ribbon = saturate(1.35 * (1.0 - lateral * lateral)) * after * broken * min(1.0, 1.7 * thread / width);
    out.cover = max(crown, ribbon);
    out.slope = vec2<f32>(shape.x * 0.8, -shape.y * 1.3) * crown
        + vec2<f32>(0.0, -2.1 * lateral) * ribbon * (1.0 - crown);
    let wiped = max(1.3 * head, footprint);
    out.cleared = (1.0 - smoothstep(0.7 * wiped, 1.25 * wiped, abs(across))) * after * (1.0 - age)
        * min(1.0, 1.3 * head / wiped);
    return out;
}

// Rings of the drops that land: every cell is hit a few times a second, each time somewhere else.
fn landing(p: vec2<f32>, footprint: f32, rain: f32) -> vec3<f32> {
    let cells = 28.0;
    let cell = vec2<i32>(floor(p * cells));
    let own = water_hash(cell, 0u);
    let clock = globals.water.y * (3.4 + 1.3 * own.x) + 7.0 * own.y;
    let hit = water_hash(cell, 1u + u32(max(floor(clock), 0.0) + 16.0));
    let age = fract(clock) / 0.45;
    if age >= 1.0 || hit.z * 0.5 + 0.5 > rain { return vec3<f32>(0.0); }
    let offset = (fract(p * cells) - 0.5 - 0.2 * hit.xy) / cells;
    let r = max(length(offset), 1e-4);
    let width = max(0.0035, 0.8 * footprint);
    let x = (r - 0.27 / cells * sqrt(age)) / width;
    let ring = exp(-x * x) * (1.0 - age) * (1.0 - age) * (0.0035 / width);
    return vec3<f32>(offset / r * (-2.2 * x * ring), min(1.0, 1.4 * ring));
}

fn car_water(n: vec3<f32>, place: vec3<f32>, local: vec3<f32>, wet: f32, force: vec3<f32>, glass: bool) -> CarWater {
    let area = cross(dpdx(local), dpdy(local));
    let face = area / max(length(area), 1e-12);
    let rain = globals.water.z;
    // -force.x is the wind, 1 for each 12 m/s.
    let wind = max(-force.x, 0.0);
    let driven = smoothstep(0.7, 2.0, wind);
    let gale = smoothstep(2.2, 5.0, wind);
    var p = local.xy;
    var lengthwise = true;
    // Where a drop runs by its own weight: along the first axis or, on upright panels, down the second.
    var fall = vec2<f32>(0.0);
    var upright = true;
    let up = abs(n.z);
    let steep = sqrt(max(1.0 - up * up, 0.0));
    if abs(face.x) > max(abs(face.y), abs(face.z)) {
        p = local.yz; lengthwise = false;
        fall = vec2<f32>(-p.y, p.x);
    } else if abs(face.y) > abs(face.z) {
        p = local.xz;
        // The wind slants the tracks on the doors.
        fall = vec2<f32>(-p.y, p.x - (p.y - 0.6) * 0.45 * min(wind, 2.2));
    } else {
        fall = vec2<f32>(p.x * sign(n.x), p.y);
        upright = false;
    }
    let footprint = max(length(dpdx(p)), length(dpdy(p)));
    let top = smoothstep(-0.65, 0.20, n.z);
    // A car this far away shows no drops, only the blur of them.
    if footprint >= 0.07 { return CarWater(n, 0.0, 0.3 * wet * top, 1.0); }
    // Water does not lie evenly: patches of a hand's width hold more of it.
    let patches = sin(p.x * 23.0 + 2.0 * sin(p.y * 17.0)) * sin(p.y * 29.0 + 1.7 * sin(p.x * 11.0));
    let held = wet * select(1.0, 0.72, glass) + 0.14 * patches * wet - 0.34 * gale;
    let stretch = mix(1.0, 0.62, driven);
    // Wind takes the large drops off first and leaves the fine ones.
    let small = beads(p, 0.0068, held * 0.92, stretch, footprint, 11u);
    let turned = vec2<f32>(0.8 * p.x - 0.6 * p.y, 0.6 * p.x + 0.8 * p.y);
    let medium = beads(turned, 0.0135, held * mix(0.82, 0.62, driven), 1.0, footprint, 23u);
    let large = beads(p + 0.31, 0.027, held * mix(0.72, 0.3, driven) - 0.2 * gale, stretch, footprint, 37u);
    let medium_slope = vec2<f32>(0.8 * medium.x + 0.6 * medium.y, -0.6 * medium.x + 0.8 * medium.y);
    var slope = mix(mix(small.xy, medium_slope, medium.z), large.xy, large.z);
    var cover = max(max(small.z, medium.z), large.z);
    var fine = small.w + medium.w + large.w;

    // Runs by weight: seldom on the flat, all the time on glass and doors.
    let running = wet * (0.3 + 0.6 * rain) * smoothstep(0.12, 0.5, steep) * (1.0 - gale);
    if running > 0.0 {
        let run = tracks(fall.x, fall.y, globals.water.y * 0.085, 0.032, 0.40, 0.0034, running, footprint, 41u);
        let back = select(vec2<f32>(run.slope.x * sign(n.x), run.slope.y), vec2<f32>(run.slope.y, -run.slope.x), upright);
        slope = mix(slope * (1.0 - run.cleared), back, run.cover);
        cover = max(cover * (1.0 - run.cleared), run.cover);
        fine *= 1.0 - run.cleared;
    }
    if lengthwise && driven > 0.0 {
        let flow = globals.water.w;
        let water = wet * driven * (0.5 + 0.5 * rain);
        // Drops with a tail at first; near full speed the water lies in long threads that hardly break.
        var stream = Track(vec2<f32>(0.0), 0.0, 0.0);
        if gale < 1.0 {
            stream = tracks(-p.x, p.y, flow, 0.029, 0.38, 0.0034, water * (1.0 - gale), footprint, 53u);
        }
        if gale > 0.0 {
            let long = tracks(-p.x, p.y + 0.2, flow * 1.15, 0.021, 0.95, 0.0036, water * gale, footprint, 59u);
            stream = Track(mix(stream.slope, long.slope, long.cover), max(stream.cover, long.cover),
                max(stream.cleared, long.cleared));
        }
        let threads = tracks(-p.x, p.y + 0.4, flow * 1.3, 0.0135, 0.27, 0.0022, water * 0.92, footprint, 67u);
        let cleared = max(stream.cleared, threads.cleared);
        slope = mix(slope * (1.0 - cleared), vec2<f32>(-threads.slope.x, threads.slope.y), threads.cover);
        slope = mix(slope, vec2<f32>(-stream.slope.x, stream.slope.y), stream.cover);
        cover = max(cover * (1.0 - cleared), max(stream.cover, threads.cover));
        fine *= 1.0 - cleared;
    }
    if rain > 0.001 {
        let ring = landing(p, footprint, rain) * smoothstep(0.1, 0.6, n.z) * select(0.55, 1.0, glass);
        slope += ring.xy;
        cover = max(cover, 0.6 * ring.z);
    }

    // The slope lies in the panel's chart; bring it to the world.
    let dx = dpdx(place); let dy = dpdy(place);
    let u = cross(dy, n); let v = cross(n, dx);
    let det = dot(dx, u);
    let tilt = (dot(slope, dpdx(p)) * u + dot(slope, dpdy(p)) * v) * sign(det) / max(abs(det), 1e-12);
    let near = 1.0 - smoothstep(0.02, 0.07, footprint);
    // Little rain reaches what faces down.
    let reached = top * near;
    return CarWater(normalize(n - tilt * reached), cover * reached, min(fine, 0.8) * top,
        smoothstep(0.0012, 0.0045, footprint));
}

// The width of a lamp's image: broad on beads too small to draw, and a little softer on a drop than on the coat.
fn drop_lobe(lobe: f32, water: CarWater) -> f32 {
    let drop = mix(lobe, min(lobe, 260.0), water.cover * (1.0 - water.coarse));
    return mix(drop, min(lobe, 60.0), water.fine);
}

// A lamp's image that is spread out by drops too small to draw is dimmer, too.
fn lamp_share(lobe: f32, water: CarWater) -> f32 {
    return mix(1.0, sqrt(min(1.0, 60.0 / lobe)), water.fine);
}

// Where a lamp is mirrored. A drop a few pixels wide would switch a bright lamp on and off from pixel to pixel, so from
// further away it only bends the image that lies on the panel.
fn lamp_normal(n: vec3<f32>, water: CarWater) -> vec3<f32> {
    return normalize(mix(water.normal, n, 0.95 * water.coarse));
}

// Drops bend the light that falls on what is under them: a bright crescent on the far side from the light and a dark
// rim, which makes a drop readable on paint of any colour.
fn drop_lens(water: CarWater, n: vec3<f32>, sun: vec3<f32>) -> f32 {
    let lean = water.normal - n * dot(water.normal, n);
    let toward = normalize(sun + vec3<f32>(0.0, 0.0, 0.6));
    return max(0.35, 1.0 + water.cover * (0.22 - 0.95 * dot(lean, toward) - 0.6 * dot(lean, lean)));
}

// `film` is how far the panel is wet between its drops, `matte` the share of it that stays a satin finish.
fn drops_on_paint(paint: vec3<f32>, water: CarWater, n: vec3<f32>, v: vec3<f32>, world: vec3<f32>, sun: vec3<f32>,
    visibility: f32, occlusion: f32, intensity: f32, film: f32, matte: f32) -> vec3<f32> {
    // Beads too small to draw blur what the panel mirrors and lift it a little.
    let width = min(0.5, mix(0.10, 0.34, matte) + 0.35 * water.fine);
    let ray = probe_direction(world, reflect(-v, water.normal), width);
    let mirrored = layer_environment(ray, width, env_scale * textureSampleLevel(env_map, env_sampler, ray, 0.0).rgb);
    let share = layer_reflectance(vec3<f32>(0.021), saturate(dot(water.normal, v)), width) + 0.10 * water.fine;
    let glint = visibility * rig.color[0].xyz * surface_brdf(water.normal, v, sun, max(0.13, width), vec3<f32>(0.021));
    let base = paint_linear(paint);
    let coated = base * drop_lens(water, n, sun) * (1.0 - share) + occlusion * (mirrored * share * intensity + glint);
    return paint_encoded(mix(base, coated, film * mix(1.0 - 0.48 * matte, 1.0, water.cover)));
}

// A drop on glass shows the surroundings upside down, dark above and the sky below.
fn drops_on_glass(pane: vec4<f32>, water: CarWater, n: vec3<f32>, v: vec3<f32>) -> vec4<f32> {
    if water.cover <= 0.0 { return pane; }
    let through = normalize(-v - 1.9 * (water.normal - n) + 0.15 * n);
    let seen = env_scale * textureSampleLevel(env_map, env_sampler, through, 1.0).rgb;
    let body = 0.55 * water.cover;
    return vec4<f32>(mix(pane.rgb, max(pane.rgb, seen * 0.8), body), max(pane.a, body));
}
