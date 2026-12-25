// Rain that lands on a car: rings where drops hit, a shivering film, and water the wind drives back over the panels.
// Everything is in metres of the car's own space, so it sits on the car. `globals.water.z` is the rain on the car now.

fn rain_hash(cell: vec2<i32>, turn: u32) -> vec4<f32> {
    let c = bitcast<vec2<u32>>(cell);
    return flake_samples(vec4<u32>(c.x * FLAKE_AXIS.x + c.y * FLAKE_AXIS.y + turn * FLAKE_AXIS.z) + FLAKE_FACE);
}

// Slope and coverage of the rings of one grid. Every cell is hit a few times a second, each time somewhere else.
fn impact_rings(panel: vec2<f32>, cells: f32, footprint: f32, rain: f32) -> vec3<f32> {
    let grid = panel * cells;
    let cell = vec2<i32>(floor(grid));
    let own = rain_hash(cell, 0u);
    let clock = globals.water.y * (3.6 + 1.3 * own.x) + 7.0 * own.y;
    let hit = rain_hash(cell, 1u + u32(max(floor(clock), 0.0) + 16.0));
    let age = fract(clock) / 0.55;
    if age >= 1.0 || hit.z * 0.5 + 0.5 > rain { return vec3<f32>(0.0); }
    let offset = (fract(grid) - vec2<f32>(0.5) - 0.2 * hit.xy) / cells;
    let r = max(length(offset), 1e-4);
    // A ring thinner than a pixel is drawn a pixel wide and fainter by as much.
    let width = max(0.0042, 0.8 * footprint);
    let x = (r - 0.29 / cells * sqrt(age)) / width;
    let ring = exp(-x * x) * (1.0 - age) * (1.0 - age) * (0.0042 / width);
    // The first moment is a bright burst rather than a ring.
    let burst = (1.0 - smoothstep(0.0, 0.16, age)) * exp(-r * r / (width * width * 3.0));
    return vec3<f32>(offset / r * (-2.6 * x * ring) - offset / width * 1.6 * burst, min(1.0, ring * 1.6 + burst));
}

// Rivulets on their way to the rear at a fixed speed. The layers have different speeds and the car's speed only blends
// between them, so nothing jumps when it accelerates.
fn wind_streaks(panel: vec2<f32>, lane_width: f32, cell_length: f32, speed: f32, footprint: f32, rain: f32) -> vec3<f32> {
    let y = panel.y + 0.007 * sin(panel.x * 6.7 + 1.9 * sin(panel.x * 2.3)) + 0.002 * sin(panel.x * 31.0);
    let lane = floor(y / lane_width);
    let own = rain_hash(vec2<i32>(i32(lane), 0), 3u);
    let x = (panel.x + globals.water.y * speed * (1.0 + 0.3 * own.x)) / cell_length + 5.0 * own.y;
    let drop = rain_hash(vec2<i32>(i32(floor(x)), i32(lane)), 5u);
    if drop.z * 0.5 + 0.5 > 0.25 + 0.65 * rain { return vec3<f32>(0.0); }
    let s = (fract(x) - 0.06) / (0.5 + 0.3 * drop.x);
    let across = (fract(y / lane_width) - 0.5 - 0.18 * drop.y) * lane_width;
    let thick = (0.0028 + 0.0012 * drop.w) * (1.0 + 1.3 * exp(-s * s * 160.0)) * sqrt(max(1.0 - s, 0.0));
    let width = max(thick, 0.8 * footprint);
    let lateral = across / width;
    let ribbon = max(0.0, 1.0 - lateral * lateral) * smoothstep(-0.05, 0.02, s) * (1.0 - smoothstep(0.2, 1.0, s))
        * min(1.0, thick / width);
    return vec3<f32>(0.0, -2.0 * lateral, 1.0) * ribbon;
}

// Fine waves in the water film, driven back faster as the car speeds up.
fn film_waves(p: vec2<f32>) -> vec2<f32> {
    let a = p.x * 47.0 + 2.1 * sin(p.y * 21.0) + 1.3 * sin(p.y * 57.0 + p.x * 13.0);
    let b = p.y * 71.0 + 2.6 * sin(p.x * 26.0) + sin(p.x * 61.0);
    return vec2<f32>(cos(a), 0.7 * cos(b)) * (0.6 + 0.4 * sin(p.x * 17.0 + 3.0 * p.y));
}

struct CarRain {
    // Slope in the panel's plane and how much water stands there.
    slope: vec2<f32>,
    cover: f32,
    // Share of the resting beads that the wind leaves.
    beads: f32,
};

// `along` is the pull towards the rear in the panel's plane: gravity plus the wind, 1 for each 12 m/s. `rear` says
// whether the panel's first axis is the car's length.
fn car_rain(panel: vec2<f32>, along: f32, rear: bool, up: f32) -> CarRain {
    var out = CarRain(vec2<f32>(0.0), 0.0, 1.0);
    let rain = globals.water.z;
    if rain <= 0.001 { return out; }
    let footprint = max(length(dpdx(panel)), length(dpdy(panel)));
    let near = 1.0 - smoothstep(0.012, 0.05, footprint);
    if near <= 0.0 { return out; }
    let facing_sky = smoothstep(0.0, 0.45, up);
    let wind = select(0.0, smoothstep(0.35, 1.5, along), rear);
    let fast = select(0.0, smoothstep(1.3, 2.7, along), rear);
    var water = (impact_rings(panel, 13.0, footprint, rain) + impact_rings(panel.yx * vec2<f32>(1.0, -1.0) + 0.37, 21.0, footprint, rain).yxz
        * vec3<f32>(-1.0, 1.0, 1.0)) * facing_sky * (1.0 - 0.35 * fast);
    if wind > 0.0 {
        let slow = wind_streaks(panel, 0.026, 0.21, 0.42, footprint, rain);
        let quick = wind_streaks(panel + vec2<f32>(0.0, 0.013), 0.034, 0.42, 1.7, footprint, rain);
        water += slow * wind * (1.0 - 0.6 * fast) + quick * fast * 1.25;
    }
    let calm = film_waves(panel + vec2<f32>(0.05, 0.02) * globals.water.y);
    let driven = film_waves(panel * vec2<f32>(0.62, 1.15) + vec2<f32>(1.1 * globals.water.y, 0.0));
    let film = mix(calm * 0.045, driven * 0.075, wind) * rain * facing_sky;
    out.slope = (water.xy + film) * near;
    out.cover = min(1.0, water.z) * near;
    out.beads = 1.0 - 0.8 * wind * near;
    return out;
}
