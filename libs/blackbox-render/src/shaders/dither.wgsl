// Hides the steps of the display's colours: `colour` (0 to 1, display encoded) with noise of up to one step either way,
// for a target with `steps` steps. `noise` is even, 0 to 1. The spread is triangular, so that a slow gradient has neither
// bands nor places with more noise than others. See docs/post-processing.md.
fn dithered(colour: vec3<f32>, noise: vec3<f32>, steps: f32) -> vec3<f32> {
    let even = (noise * 255.0 + 0.5) / 128.0 - 1.0;
    let spread = sign(even) * (1.0 - sqrt(1.0 - abs(even)));
    let level = clamp(colour, vec3(0.0), vec3(1.0)) * steps;
    // Black stays black and white stays white.
    let room = clamp(min(level, steps - level), vec3(0.0), vec3(1.0));
    // Rounded here: graphics cards round a little unevenly when they write the value.
    return floor(level + spread * room + 0.5) / steps;
}
