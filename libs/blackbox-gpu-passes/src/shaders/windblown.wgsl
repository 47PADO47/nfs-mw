// A leaf or a scrap of paper in the wind. `uv` runs from -1 to 1 with +x to the leaf's tip, `own` is its own number, `colour`
// the light on it.
const LEAF_SEED: f32 = 4000.0;
const PAPER_SEED: f32 = 4001.0;

fn windblown(uv: vec2<f32>, own: f32, seed: f32, colour: vec4<f32>) -> vec4<f32> {
    // Never sharper than the picture.
    let soft = clamp(max(fwidth(uv.x), fwidth(uv.y)), 0.02, 0.6);
    if seed >= PAPER_SEED {
        // Torn along its edges, with creases.
        let torn = 0.86 + 0.09 * sin(uv.y * 9.0 + own * 40.0) + 0.05 * sin(uv.x * 14.0 + own * 90.0);
        let crease = 0.90 + 0.10 * sign(sin(uv.x * 2.3 + uv.y * 3.1 + own * 20.0)) * (1.0 - soft);
        let cover = 1.0 - smoothstep(torn - soft, torn + soft, max(abs(uv.x), abs(uv.y)));
        return vec4<f32>(colour.rgb * crease, colour.a * cover);
    }
    // Widest near its stem, with teeth along the edge, on a thin stalk.
    let t = clamp((uv.x + 0.62) / 1.56, 0.0, 1.0);
    let teeth = 0.10 * sin(t * 26.0 + own * 6.0) * (1.0 - soft);
    let half_width = pow(t, 0.55) * pow(1.0 - t, 0.75) * (1.55 + teeth);
    let blade = 1.0 - smoothstep(-soft, soft, abs(uv.y) - half_width);
    let stalk = (1.0 - smoothstep(0.03, 0.03 + soft, abs(uv.y))) * step(uv.x, -0.5) * 0.7;
    let rib = 1.0 - 0.30 * (1.0 - smoothstep(0.02, 0.05 + soft, abs(uv.y)));
    let vein = 1.0 - 0.12 * (0.5 + 0.5 * sin((abs(uv.y) * 1.4 - uv.x) * 17.0)) * (1.0 - soft);
    return vec4<f32>(colour.rgb * rib * vein, colour.a * max(blade, stalk));
}
